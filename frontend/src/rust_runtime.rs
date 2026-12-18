//! Rust-release startup and project routing. The service owns workflow state;
//! this launcher owns only project setup, unit bootstrap and UI attachment.
use super::{phase,request,check_project_compatibility,selected_project,session,session_resume,run_ui};
use serde_json::{Value,json};
use waywr_backend::codec::sha256;
use std::{env,fs,io::{self,Write},os::unix::ffi::OsStrExt,path::{Component,Path,PathBuf},
    process::{Command,Stdio},thread,time::{Duration,Instant}};
use waywr_backend::execution::{FileLock,random_token,read,write,write_bytes};

mod moved;
#[derive(Clone)]
struct Ready {project:PathBuf,state:PathBuf,key:String,release:String,ipc:PathBuf,
    herdr:PathBuf,unit:String}
fn err(e:impl std::fmt::Display)->io::Error{io::Error::other(e.to_string())}
fn value(args:&[String],flag:&str)->Option<String>{args.windows(2).find(|v|v[0]==flag).map(|v|v[1].clone())}
fn selected(input:Option<String>,project:&Path,default:&Path)->io::Result<PathBuf>{
    let path=input.map(PathBuf::from).unwrap_or_else(||default.to_path_buf());
    let path=if path.is_absolute(){path}else{project.join(path)};
    if path.exists(){path.canonicalize()}else{
        let parent=path.parent().ok_or_else(||err("Path has no parent"))?;
        fs::create_dir_all(parent)?;Ok(parent.canonicalize()?.join(path.file_name().ok_or_else(||err("Path has no name"))?))
    }
}
fn prompt_project_defaults(project:&Path, input:&mut impl io::BufRead, output:&mut impl Write)->io::Result<(String,String,String)> {
    use waywr_backend::project_workflow::{DEFAULT_WORK_BRANCH,primary_branch,valid_working_branch};
    fn field(input:&mut impl io::BufRead, output:&mut impl Write,label:&str,default:&str)->io::Result<String>{
        write!(output,"{label} [{default}]: ")?; output.flush()?;
        let mut line=String::new();
        if input.read_line(&mut line)? == 0 {return Err(err("Project setup cancelled"));}
        Ok(if line.trim().is_empty(){default.to_owned()}else{line.trim().to_owned()})
    }
    let working=loop {
        let name=field(input,output,"Working branch for deliveries",DEFAULT_WORK_BRANCH)?;
        if !valid_working_branch(&name){writeln!(output,"Choose a valid local Git branch name.")?;continue;}
        if primary_branch(&name) {
            writeln!(output,"Warning: accepted deliveries will advance {name} directly.")?;
            if !matches!(field(input,output,"Use this primary branch? yes/no","no")?.to_lowercase().as_str(),"y"|"yes"){continue;}
        }
        break name;
    };
    let observed=waywr_backend::project_workflow::detect(project);
    let start=loop {
        let rev=field(input,output,"Starting revision for a new working branch","HEAD")?;
        if (!rev.starts_with('-') && !rev.chars().any(char::is_control)) &&
           (observed["head"].is_null() && rev=="HEAD" || waywr_backend::development::git(project,&["rev-parse","--verify",&format!("{rev}^{{commit}}")]).is_ok()) { break rev; }
        writeln!(output,"Choose an existing commit or ref (HEAD for a new repository).")?;
    };
    let suggested = waywr_backend::project_workflow::suggested_merge_target(&observed, &working);
    let target = loop {
        let name = field(input, output, "Target branch for a later confirmed merge", suggested)?;
        if valid_working_branch(&name) { break name; }
        writeln!(output, "Choose a valid local target branch name.")?;
    };
    Ok((working,start,target))
}

fn init_project(project:&Path)->io::Result<()> {
    waywr_backend::project_layout::check(project).map_err(err)?;
    use std::io::IsTerminal;
    let (working,start,merge_target)=if io::stdin().is_terminal() && io::stderr().is_terminal() {
        let (work, start, target) = prompt_project_defaults(project,&mut io::stdin().lock(),&mut io::stderr().lock())?;
        (work, start, Some(target))
    }else{(waywr_backend::project_workflow::DEFAULT_WORK_BRANCH.to_owned(),"HEAD".to_owned(),None)};
    let preferences=waywr_backend::model_runtime::initial_preferences().map_err(err)?;
    let baseline_input=waywr_backend::project_workflow::initialize_git(project,&working,&start).map_err(err)?;
    let root=project.join(".waywr");fs::create_dir_all(&root)?;
    let key=random_token().map_err(err)?;

    write(&root.join("coordinator.json"),&preferences,true).map_err(err)?;

    waywr_backend::project_workflow::initialize_with_target(project,&working,&start,baseline_input,merge_target.as_deref()).map_err(err)?;
    write_bytes(&root.join("project.toml"),format!("schema_version = 2\nproject_key = \"{key}\"\n[execution]\nhost = \"systemd-user-v1\"\n[conversation]\nschema_version = 6\n").as_bytes(),true).map_err(err)?;
    Ok(())
}
fn registry(args:&[String])->io::Result<PathBuf>{
    let chosen=value(args,"--registry-dir").map(PathBuf::from).unwrap_or_else(||{
        env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state"))
            .join("wayward-wrangler")
    });
    if !chosen.is_absolute(){return Err(err("Registry directory must be absolute"));}
    Ok(chosen)
}
pub(super) fn relocate_registration(project:&Path,old:&Path,new:&Path,key:&str,args:&[String])->io::Result<()> {
    let root=registry(args)?;if !root.exists(){return Ok(())}
    let _lock=FileLock::exclusive(&root.join("registry.lock")).map_err(err)?;
    let path=root.join("locations.json");if !path.exists(){return Ok(())}
    let mut document=read(&path).map_err(err)?;
    if document["schema_version"]!=1||!document["projects"].is_object(){return Err(err("Unsupported location registry; migration retained for reconciliation"))}
    let expected=json!({"project":project,"state":old});let destination=json!({"project":project,"state":new});
    if document["projects"].as_object().unwrap().iter().any(|(other,v)|other!=key&&v["state"]==destination["state"]){return Err(err("Canonical state is registered to another project"))}
    if let Some(current)=document["projects"].get(key){
        if current!=&expected&&current!=&destination{return Err(err("Registered project location differs; preserve and reconcile"))}
        document["projects"][key]=destination;write(&path,&document,false).map_err(err)?;
    }
    Ok(())
}
fn retired_owner_is_gone(key:&str,args:&[String])->io::Result<()> {
    let unit=format!("waywr-{key}.service");
    let loaded=Command::new("systemctl").args(["--user","show","--property=LoadState","--value",&unit]).output()?;
    if !loaded.status.success(){return Err(err(format!(
        "Cannot verify whether previous project service {unit} is gone; registration preserved")));}
    if String::from_utf8_lossy(&loaded.stdout).trim()!="not-found"{
        return Err(err(format!("Previous project service {unit} still exists; registration preserved")));
    }
    let runtime=value(args,"--ipc-dir").map(PathBuf::from).or_else(||env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
        .unwrap_or_else(||PathBuf::from(format!("/run/user/{}",unsafe{libc::geteuid()})));
    let socket=runtime.join("waywr").join(format!("{key}.sock"));
    match fs::symlink_metadata(&socket){
        Ok(_)=>Err(err(format!("Previous project socket {} still exists; registration preserved",socket.display()))),
        Err(error) if error.kind()==io::ErrorKind::NotFound=>Ok(()),
        Err(error)=>Err(error),
    }
}
fn register_project(project:&Path,state:&Path,key:&str,args:&[String])->io::Result<()> {
    register_project_checked(project,state,key,args,|old|retired_owner_is_gone(old,args))
}
fn replaceable_state(state:&Path,key:&str)->io::Result<bool>{
    let metadata=match fs::symlink_metadata(state){
        Ok(metadata)=>metadata,
        Err(error) if error.kind()==io::ErrorKind::NotFound=>return Ok(true),
        Err(error)=>return Err(error),
    };
    if !metadata.file_type().is_dir(){return Ok(false);}
    let mut entries=fs::read_dir(state)?;
    let Some(entry)=entries.next().transpose()? else{return Ok(false)};
    if entry.file_name()!="project-identity.json" || entries.next().transpose()?.is_some() ||
        !fs::symlink_metadata(entry.path())?.file_type().is_file(){return Ok(false);}
    let marker=read(&entry.path()).map_err(err)?;
    Ok(marker==json!({"schema_version":1,"project_key":key}))
}
fn register_project_checked<F>(project:&Path,state:&Path,key:&str,args:&[String],owner_gone:F)->io::Result<()>
where F:Fn(&str)->io::Result<()> {
    let root=registry(args)?;fs::create_dir_all(&root)?;
    let deadline=Instant::now()+Duration::from_secs(10);
    let _lock=loop{match FileLock::exclusive(&root.join("registry.lock")){
        Ok(lock)=>break lock,
        Err(message) if message.starts_with("Already owned:")=>{
            if Instant::now()>=deadline{return Err(err("Project location registry lock did not clear"));}
            thread::sleep(Duration::from_millis(100));
        },Err(message)=>return Err(err(message))
    }};
    let index=root.join("locations.json");
    let mut document=if index.exists(){read(&index).map_err(err)?}
        else{json!({"schema_version":1,"projects":{}})};
    if document["schema_version"]!=1 || !document["projects"].is_object(){return Err(err("Unsupported project location index"));}
    let entry=json!({"project":project,"state":state});
    let projects=document["projects"].as_object_mut().ok_or_else(||err("Invalid location index"))?;
    let conflicts:Vec<String>=projects.iter().filter(|(other,item)|other.as_str()!=key && item["state"]==entry["state"])
        .map(|(old,_)|old.clone()).collect();
    for old in &conflicts{
        if old.len()!=32 || !old.bytes().all(|byte|byte.is_ascii_hexdigit()){
            return Err(err("Previous project identity is malformed; registration preserved"));
        }
        if projects[old]["project"]!=entry["project"]{
            return Err(err("State directory is registered to another project"));
        }
        if !replaceable_state(state,key)?{
            return Err(err("Previous project state or execution records still exist; registration preserved"));
        }
        owner_gone(old)?;
    }
    if let Some(old)=projects.get(key){
        if old!=&entry{return Err(err("Project key has a different registered location; explicit rebind required"));}
    }
    let entry_changed = !projects.contains_key(key) || !conflicts.is_empty();
    for old in &conflicts { projects.remove(old); }
    if entry_changed { projects.insert(key.into(),entry); }
    let directory = moved::directory_identity(project)?;
    if entry_changed || document["directory_ids"][key] != directory {
        if let Some(ids) = document["directory_ids"].as_object_mut() {
            for old in conflicts { ids.remove(&old); }
        }
        document["directory_ids"][key] = directory;
        write(&index,&document,false).map_err(err)?;
    }
    let marker=state.join("project-identity.json");
    write(&marker,&json!({"schema_version":1,"project_key":key}),true).map_err(err)?;
    Ok(())
}
fn attachment_can_retry(state: &Path, reply: &Value) -> bool {
    if reply["code"] == "busy" && reply["execution_state"] == "not_accepted" {
        return true;
    }
    // A compatible service from an earlier build used invalid_request for this
    // pre-claim lock refusal. Match only the fence for the selected project.
    reply["code"] == "invalid_request" && reply["execution_state"] == "not_applicable"
        && reply["message"] == format!("Already owned: {}", state.join("supervision/fence.lock").display())
}

fn service_peer(ready: &Ready) -> io::Result<std::os::unix::net::UnixStream> {
    session(ready.ipc.to_str().ok_or_else(||err("Non-UTF8 IPC path"))?, &ready.key, &ready.release, "command")
}
fn request_service(ready:&Ready,kind:&str,body:Value)->io::Result<Value>{
    let mut peer = service_peer(ready)?;
    let result=request(&mut peer,kind,"bootstrap",body)?;
    if result.kind=="error"{return Err(err(result.body));}
    Ok(result.body)
}
fn attach_terminal(ready: &Ready, pane: Value) -> io::Result<Value> {
    let mut peer = service_peer(ready)?;
    let body = json!({"pane":pane});
    let start = Instant::now();
    let deadline = start + Duration::from_secs(10);
    let mut delay = Duration::from_millis(25);
    let mut announced = false;
    loop {
        let result = request(&mut peer, "ui.attach_direct", "attach", body.clone())?;
        if result.kind == "ui.attach_direct_result" { return Ok(result.body); }
        if result.kind != "error" { return Err(err("Unexpected reply while opening the project terminal")); }
        if !attachment_can_retry(&ready.state, &result.body) {
            return Err(err(result.body["message"].as_str().unwrap_or("Terminal attachment refused")));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut,
                "The project service is still busy. Reopen Waywr to attach to it."));
        }
        if !announced && start.elapsed() >= Duration::from_millis(500) {
            eprintln!("waywr: Waiting for the project service to accept this terminal…");
            announced = true;
        }
        thread::sleep(delay.min(remaining));
        delay = (delay * 2).min(Duration::from_millis(250));
    }
}
fn unit_state(unit:&str)->io::Result<String>{
    let output=Command::new("systemctl").args(["--user","show","--property=ActiveState","--value",unit]).output()?;
    if !output.status.success(){return Err(err(String::from_utf8_lossy(&output.stderr)));}
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
fn service_command(root:&Path,ready:&Ready)->Vec<String>{
    let mut command=vec![root.join("bin/waywr-service").to_string_lossy().into_owned(),
        "--project".into(),ready.project.to_string_lossy().into_owned(),
        "--state-dir".into(),ready.state.to_string_lossy().into_owned(),
        "--project-key".into(),ready.key.clone(),"--release-id".into(),ready.release.clone(),
        "--ipc".into(),ready.ipc.to_string_lossy().into_owned(),
        "--runner".into(),root.join("bin/waywr-runner").to_string_lossy().into_owned(),
        "--frontend".into(),root.join("bin/waywr").to_string_lossy().into_owned()];
    if !ready.herdr.as_os_str().is_empty(){command.extend(["--herdr-socket".into(),ready.herdr.to_string_lossy().into_owned()]);}
    command
}
// Locate the previous pair from the exact running command, independent of the
// new bundle's installation layout. /proc still identifies a deleted old ELF.
fn previous_service_root(ready:&Ready,prior:&str,arguments:&[u8],executable:&Path)->io::Result<PathBuf>{
    let argv0=arguments.split(|b|*b==0).next().filter(|s|!s.is_empty())
        .ok_or_else(||err("Previous service command is empty; service preserved"))?;
    let service=Path::new(std::ffi::OsStr::from_bytes(argv0));
    let root=service.parent().filter(|p|p.file_name().is_some_and(|name|name=="bin"))
        .and_then(Path::parent).filter(|_|service.is_absolute()&&service.file_name().is_some_and(|name|name=="waywr-service"))
        .ok_or_else(||err("Previous service has no paired executable path; service preserved"))?;
    let deleted=[argv0,b" (deleted)"].concat();
    if executable.as_os_str().as_bytes()!=argv0 && executable.as_os_str().as_bytes()!=deleted{
        return Err(err("Previous service executable differs from its command; service preserved"));
    }
    let mut previous=ready.clone();previous.release=prior.into();
    let expected=service_command(root,&previous);
    let expected=expected.iter().flat_map(|s|s.as_bytes().iter().copied().chain([0])).collect::<Vec<_>>();
    if arguments!=expected{return Err(err("Previous service command differs from this project; service preserved"));}
    Ok(root.to_path_buf())
}
pub(super) fn verify_previous_service(project:&Path,state:&Path,key:&str,release:&str,arguments:&[u8],executable:&Path)->io::Result<()> {
    let argv=arguments.split(|b|*b==0).filter(|v|!v.is_empty()).map(|v|String::from_utf8(v.to_vec()).map_err(err)).collect::<io::Result<Vec<_>>>()?;
    let ipc=value(&argv,"--ipc").ok_or_else(||err("Previous service IPC path missing"))?;
    let ready=Ready{project:project.into(),state:state.into(),key:key.into(),release:release.into(),
        ipc:ipc.into(),herdr:value(&argv,"--herdr-socket").unwrap_or_default().into(),unit:format!("waywr-{key}.service")};
    previous_service_root(&ready,release,arguments,executable).map(|_|())
}
fn handover_idle_service(ready:&Ready)->io::Result<Option<String>> {
    use std::os::fd::AsRawFd;
    let owner=read(&ready.state.join("supervision/owner.json")).map_err(err)?;
    let prior=owner["release_id"].as_str().ok_or_else(||err("Service owner release missing"))?;
    if prior==ready.release{return Ok(None);}
    if owner["project_key"]!=ready.key || prior.is_empty() || prior.len()>64 ||
        !prior.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)) || prior.starts_with('.'){
        return Err(err("Previous service ownership is invalid; service preserved"));
    }
    let pid=Command::new("systemctl").args(["--user","show","--property=MainPID","--value",&ready.unit]).output()?;
    if !pid.status.success(){return Err(err("Cannot verify previous service owner"));}
    let pid:u32=String::from_utf8_lossy(&pid.stdout).trim().parse().map_err(err)?;
    if pid<=1{return Err(err("Previous service has no verifiable main process; service preserved"));}
    let arguments=fs::read(format!("/proc/{pid}/cmdline"))?;
    let executable=fs::read_link(format!("/proc/{pid}/exe"))?;
    previous_service_root(ready,prior,&arguments,&executable)?;
    let mut peer=session(ready.ipc.to_str().ok_or_else(||err("Non-UTF8 IPC path"))?,&ready.key,prior,"command")?;
    let mut creds:libc::ucred=unsafe{std::mem::zeroed()};
    let mut size=std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    if unsafe{libc::getsockopt(peer.as_raw_fd(),libc::SOL_SOCKET,libc::SO_PEERCRED,
        (&raw mut creds).cast(),&mut size)}!=0 || creds.pid<=0 || creds.pid as u32!=pid{
        return Err(err("Project socket and service process differ; service preserved"));
    }
    // Old services may be unable to serialize a large project snapshot. Their
    // bounded status reply proves the same project; quiescence is checked below.
    let snapshot=request(&mut peer,"session.status","handover-inspect",json!({}))?;
    if snapshot.kind!="session.status_result"||snapshot.body["project_key"]!=ready.key{
        return Err(err("Previous service did not prove this project's state; service preserved"));
    }
    drop(peer);
    if super::rust_maintenance::stop_quiescent_project(&ready.project,&ready.state,&ready.key).is_err(){
        // The UI speaks the existing wire contract. A busy owner is a connection
        // target, not an update error. Retain its exact release in IPC only.
        eprintln!("waywr: Connected to the running project service; application replacement will occur when idle.");
        return Ok(Some(prior.to_owned()));
    }
    // Owned units are transient --collect units. Never rewrite a persistent or
    // unrelated definition to make a replacement fit.
    let deadline=Instant::now()+Duration::from_secs(5);
    loop{
        let loaded=Command::new("systemctl").args(["--user","show","--property=LoadState","--value",&ready.unit]).output()?;
        if loaded.status.success()&&String::from_utf8_lossy(&loaded.stdout).trim()=="not-found"{break;}
        if Instant::now()>=deadline{return Err(err("Idle service stopped but its unit is still loaded; project state preserved"));}
        thread::sleep(Duration::from_millis(50));
    }
    Ok(None)
}
fn ensure_service(root:&Path,ready:&mut Ready)->io::Result<()> {
    let lock_path=ready.state.join("session/start.lock");
    let lock_deadline=Instant::now()+Duration::from_secs(10);
    let _start_lock=loop{
        match FileLock::exclusive(&lock_path){Ok(lock)=>break lock,Err(error) if error.starts_with("Already owned:")=>{
            if Instant::now()>=lock_deadline{return Err(err("Project service startup lock did not clear"));}
            thread::sleep(Duration::from_millis(100));
        },Err(error)=>return Err(err(error))}
    };
    if request_service(ready,"session.status",json!({})).is_ok(){return Ok(());}
    let deadline=Instant::now()+Duration::from_secs(10);
    loop{
        let state=unit_state(&ready.unit)?;
        if matches!(state.as_str(),"inactive"|"failed"){break;}
        if state=="active" && request_service(ready,"session.status",json!({})).is_ok(){return Ok(());}
        if state=="active"{
            if let Some(prior)=handover_idle_service(ready)?{ready.release=prior;return Ok(());}
            if matches!(unit_state(&ready.unit)?.as_str(),"inactive"|"failed"){break;}
        }
        if Instant::now()>=deadline{return Err(io::Error::new(io::ErrorKind::TimedOut,format!("Project service {} did not settle; inspect its journal",ready.unit)));}
        thread::sleep(Duration::from_millis(100));
    }
    let command=service_command(root,ready);
    let loaded=Command::new("systemctl").args(["--user","show","--property=LoadState","--value",&ready.unit]).output()?;
    if !loaded.status.success(){return Err(err("Could not inspect project unit definition"));}
    let state=String::from_utf8_lossy(&loaded.stdout);
    let started=if state.trim()=="loaded"{
        let actual=Command::new("systemctl").args(["--user","show","--property=ExecStart","--value",&ready.unit]).output()?;
        let text=String::from_utf8_lossy(&actual.stdout);
        if !actual.status.success() || !command.iter().all(|arg|text.contains(arg)){
            return Err(err("Loaded project unit differs from this bound release/project"));
        }
        Command::new("systemctl").args(["--user","start",&ready.unit]).output()?
    }else if state.trim()=="not-found"{
        Command::new("systemd-run").args(["--user","--collect",&format!("--unit={}",ready.unit),
            "--property=Restart=on-failure","--property=RestartSec=1s",
            "--property=StartLimitBurst=3","--property=StartLimitIntervalSec=30"])
            // Forward the caller's runtime locations and SDK credential variables;
            // values remain in the process environment, never project evidence.
            .args(env::vars_os().filter(|(key,_)|{
                let key=key.to_string_lossy();waywr_backend::adapters::ENV_KEYS.contains(&key.as_ref())||key.starts_with("XDG_")||key.ends_with("_API_KEY")||key.ends_with("_AUTH_TOKEN")||key=="GOOGLE_APPLICATION_CREDENTIALS"
            }).map(|(key,value)|{let mut arg=std::ffi::OsString::from("--setenv=");arg.push(key);arg.push("=");arg.push(value);arg}))
            .args(&command).output()?
    }else{return Err(err("Could not determine project unit load state"));};
    if !started.status.success(){return Err(err(format!("Project service failed to start: {}",String::from_utf8_lossy(&started.stderr))));}
    let deadline=Instant::now()+Duration::from_secs(10);
    while Instant::now()<deadline{
        if request_service(ready,"session.status",json!({})).is_ok(){return Ok(());}
        thread::sleep(Duration::from_millis(100));
    }
    if let Ok(pending) = read(&ready.state.join("pending-location.json"))
        && let Some(reason) = pending["error"].as_str() {
        return Err(err(format!("Could not finish moving this project: {reason}")));
    }
    Err(io::Error::new(io::ErrorKind::TimedOut,format!("Project service {} did not become ready; inspect its journal",ready.unit)))
}
fn prepare(root:&Path,manifest:&Value,args:&[String],setup:bool)->io::Result<Option<Ready>> {
    let project=selected_project(args)?;
    waywr_backend::project_layout::check(&project).map_err(err)?;
    super::rust_bundle::validate(root)?;
    let configuration=project.join(".waywr/project.toml");
    if !configuration.exists(){
        if !setup{return Ok(None);}
        init_project(&project)?;
    }
    let state=selected(value(args,"--state-dir"),&project,&project.join(".waywr/state"))?;
    // Outside the replaceable state directory so renewal remains serialized
    // across its rename and a crash can resume the journal on the next launch.
    let _startup=FileLock::exclusive(&project.join(".waywr/startup.lock")).map_err(err)?;
    moved::adopt_if_moved(&project,&state,args)?;
    super::rust_session::prepare(&project,&state,manifest)?;
    check_project_compatibility(root,manifest,&project,args)?;
    let config:toml::Value=toml::from_str(&fs::read_to_string(&configuration)?).map_err(err)?;
    let key=config["project_key"].as_str().ok_or_else(||err("Project key missing"))?.to_owned();
    let host=config["schema_version"].as_integer()==Some(2) &&
        config.get("execution").and_then(|v|v.get("host")).and_then(toml::Value::as_str)==Some("systemd-user-v1");
    let state_schema=if config.get("conversation").and_then(|v|v.get("schema_version"))
        .and_then(toml::Value::as_integer)==Some(6){9}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(5){8}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(4){7}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(3){6}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(2){5}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(1){4}else{3};
    if !(host || config["schema_version"].as_integer()==Some(1)) || key.len()!=32 || !key.bytes().all(|c|c.is_ascii_hexdigit()){
        return Err(err("Unsupported project identity"));
    }
    let release=manifest["release_id"].as_str().ok_or_else(||err("Release ID missing"))?.to_owned();
    register_project(&project,&state,&key,args)?;
    if host{
        write(&state.join("state-contract.json"),&json!({"schema_version":1,
            "state_schema":state_schema,"execution_host":"systemd-user-v1","project_key":key}),true).map_err(err)?;
    }
    let endpoint=project.join(".waywr/herdr.json");
    let selected_socket=if host{String::new()}else if endpoint.exists(){
        let existing=read(&endpoint).map_err(err)?;
        if existing["schema_version"]!=1 || existing["project_key"]!=key{
            return Err(err("Herdr endpoint belongs to another project"));
        }
        let recorded=existing["socket"].as_str().ok_or_else(||err("Recorded Herdr socket missing"))?;
        if let Some(requested)=value(args,"--herdr-socket"){
            if requested!=recorded{return Err(err("Herdr endpoint differs from saved project configuration"));}
        }
        recorded.to_owned()
    }else{
        value(args,"--herdr-socket").or_else(||env::var("HERDR_SOCKET_PATH").ok())
            .unwrap_or_else(||format!("{}/.config/herdr/herdr.sock",env::var("HOME").unwrap_or_default()))
    };
    // The supported `herdr` client starts its server on a cold attach. Freeze
    // the explicit endpoint before that socket exists; never infer a focused
    // or unrelated server from the absence of the configured path.
    let socket=PathBuf::from(selected_socket);
    if !host && !socket.is_absolute(){return Err(err("Herdr socket must be absolute"));}
    if !host && !endpoint.exists(){write(&endpoint,&json!({"schema_version":1,"project_key":key,"socket":socket}),true).map_err(err)?;}
    let runtime=value(args,"--ipc-dir").map(PathBuf::from).or_else(||env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
        .unwrap_or_else(||PathBuf::from(format!("/run/user/{}",unsafe{libc::geteuid()})));
    if !runtime.is_absolute(){return Err(err("IPC directory must be absolute"));}
    let ipc=runtime.join("waywr").join(format!("{key}.sock"));
    if ipc.as_os_str().as_bytes().len()>=108{
        return Err(err("Project IPC socket path exceeds Linux SUN_LEN; select a shorter --ipc-dir before starting the service"));
    }
    let mut ready=Ready{project,state,key:key.clone(),release,ipc,herdr:socket,unit:format!("waywr-{key}.service")};
    ensure_service(root,&mut ready)?;
    Ok(Some(ready))
}
pub fn service_call(root:&Path,manifest:&Value,args:&[String],kind:&str,body:Value)->io::Result<Value>{
    // Inspection/cancellation addresses the current owner. It must not renew a
    // session, start work, or replace its ledger before looking up a command.
    if kind=="command_get" || (kind=="command" && matches!(body["action"].as_str(),
        Some("stop_session"|"cancel_conversation"|"cancel_task"|"development.cancel"))) {
        return existing_service_call(manifest,args,kind,body);
    }
    let ready=prepare(root,manifest,args,false)?.ok_or_else(||err("Project is not initialized"))?;
    request_service(&ready,kind,body)
}
pub(super) fn service_socket(_project:&Path,args:&[String],key:&str)->io::Result<PathBuf>{
    let runtime=value(args,"--ipc-dir").map(PathBuf::from)
        .or_else(||env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
        .unwrap_or_else(||PathBuf::from(format!("/run/user/{}",unsafe{libc::geteuid()})));
    if !runtime.is_absolute(){return Err(err("IPC directory must be absolute"));}
    Ok(runtime.join("waywr").join(format!("{key}.sock")))
}
pub(super) fn existing_service_call(manifest:&Value,args:&[String],kind:&str,body:Value)->io::Result<Value>{
    use std::os::fd::AsRawFd;
    let project=selected_project(args)?;
    let config:toml::Value=toml::from_str(&fs::read_to_string(project.join(".waywr/project.toml"))?).map_err(err)?;
    let key=config["project_key"].as_str().filter(|s|s.len()==32&&s.bytes().all(|c|c.is_ascii_hexdigit())).ok_or_else(||err("Invalid project key"))?;
    let socket=service_socket(&project,args,key)?;
    let state=value(args,"--state-dir").map(PathBuf::from).unwrap_or_else(||project.join(".waywr/state"));
    let state=if state.is_absolute(){state}else{project.join(state)}.canonicalize()?;
    let owner=read(&state.join("supervision/owner.json")).map_err(err)?;
    if owner["project_key"]!=key {return Err(err("Project service owner identity differs"));}
    let release=owner["release_id"].as_str().or_else(||manifest["release_id"].as_str()).ok_or_else(||err("Service release ID missing"))?;
    let mut peer=super::session(socket.to_str().ok_or_else(||err("Non-UTF8 IPC socket"))?,key,release,"command")
        .map_err(|_|err("Project service unavailable; opening a view will not start execution"))?;
    let mut creds:libc::ucred=unsafe{std::mem::zeroed()};
    let mut size=std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    if unsafe{libc::getsockopt(peer.as_raw_fd(),libc::SOL_SOCKET,libc::SO_PEERCRED,(&raw mut creds).cast(),&mut size)}!=0 ||
        creds.pid<=1 || creds.uid!=unsafe{libc::geteuid()}{return Err(err("Cannot verify current project service peer"));}
    verify_previous_service(&project,&state,key,release,&fs::read(format!("/proc/{}/cmdline",creds.pid))?,
        &fs::read_link(format!("/proc/{}/exe",creds.pid))?)?;
    let reply=super::request(&mut peer,kind,"view-control",body)?;
    if reply.kind=="error"{return Err(err(reply.body));}
    Ok(reply.body)
}
pub fn initialize(root:&Path,manifest:&Value,args:&[String])->io::Result<()> {
    let project=init_selection(args)?;
    check_project_compatibility(root,manifest,&project,args)?;
    if !project.join(".waywr/project.toml").exists(){init_project(&project)?;}
    let config:toml::Value=toml::from_str(&fs::read_to_string(project.join(".waywr/project.toml"))?).map_err(err)?;
    let key=config["project_key"].as_str().ok_or_else(||err("Project key missing"))?;
    let state=selected(value(args,"--state-dir"),&project,&project.join(".waywr/state"))?;
    // Initialization is project-local. Runtime review-link routing registers a
    // location only when the project is actually attached to its service.
    write(&state.join("project-identity.json"),
        &json!({"schema_version":1,"project_key":key}),true).map_err(err)?;
    let host=config["schema_version"].as_integer()==Some(2) &&
        config.get("execution").and_then(|v|v.get("host")).and_then(toml::Value::as_str)==Some("systemd-user-v1");
    let state_schema=if config.get("conversation").and_then(|v|v.get("schema_version"))
        .and_then(toml::Value::as_integer)==Some(6){9}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(5){8}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(4){7}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(3){6}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(2){5}else if config.get("conversation").and_then(|v|v.get("schema_version")).and_then(toml::Value::as_integer)==Some(1){4}else{3};
    if !host && config["schema_version"].as_integer()!=Some(1){return Err(err("Unsupported project execution contract"));}
    if host{
        write(&state.join("state-contract.json"),&json!({"schema_version":1,
            "state_schema":state_schema,"execution_host":"systemd-user-v1","project_key":key}),true).map_err(err)?;
    }
    let existing_endpoint=project.join(".waywr/herdr.json");
    let socket=PathBuf::from(if host{String::new()}else if existing_endpoint.exists(){
        let existing=read(&existing_endpoint).map_err(err)?;
        if existing["project_key"]!=key{return Err(err("Existing Herdr endpoint belongs to another project"));}
        let recorded=existing["socket"].as_str().ok_or_else(||err("Existing Herdr endpoint lacks socket"))?;
        if value(args,"--herdr-socket").as_deref().is_some_and(|requested|requested!=recorded){
            return Err(err("Existing project Herdr endpoint differs; initialization preserved it"));
        }
        recorded.to_owned()
    }else{value(args,"--herdr-socket").or_else(||env::var("HERDR_SOCKET_PATH").ok())
        .unwrap_or_else(||format!("{}/.config/herdr/herdr.sock",env::var("HOME").unwrap_or_default()))});
    if !host && !socket.is_absolute(){return Err(err("Herdr socket must be absolute"));}
    let endpoint=project.join(".waywr/herdr.json");
    if host{}else if endpoint.exists(){
        let existing=read(&endpoint).map_err(err)?;
        if existing["project_key"]!=key || existing["socket"]!=socket.to_string_lossy().as_ref(){
            return Err(err("Existing project Herdr endpoint differs; initialization preserved it"));
        }
    }else{write(&endpoint,&json!({"schema_version":1,"project_key":key,"socket":socket}),true).map_err(err)?;}
    let release=manifest["release_id"].as_str().ok_or_else(||err("Release ID missing"))?;
    let digest=sha256(&fs::read(root.join("manifest.json"))?);
    let release_path=project.join(".waywr/release.json");
    if release_path.exists(){
        let existing=read(&release_path).map_err(err)?;
        if existing["schema_version"]!=1 || existing["project_key"]!=key{
            return Err(err("Existing release record identity differs; initialization preserved it"));
        }
    }else{write(&release_path,&json!({"schema_version":1,"project_key":key,"release_id":release,
        "manifest_sha256":digest,"binding_generation":1}),true).map_err(err)?;}
    println!("{}",json!({"project":project,"project_key":key,"state":state,
        "release_id":release}));
    Ok(())
}

fn init_selection(args:&[String])->io::Result<PathBuf>{
    let explicit=value(args,"--project").map(PathBuf::from);
    let positional=args.iter().position(|part|part=="init")
        .and_then(|index|args.get(index+1)).filter(|part|!part.starts_with('-')).map(PathBuf::from);
    let current=env::current_dir()?;
    let resolve=|path:PathBuf|->io::Result<PathBuf>{
        let path=if path.is_absolute(){path}else{current.join(path)};
        let mut normalized=PathBuf::new();
        for part in path.components(){match part{
            Component::RootDir=>normalized.push(Path::new("/")),
            Component::CurDir=>{},
            Component::ParentDir=>{normalized.pop();},
            Component::Normal(value)=>normalized.push(value),
            Component::Prefix(_)=>return Err(err("Unsupported init path prefix")),
        }}
        if normalized.exists(){normalized.canonicalize()}else{
            let mut base=normalized.as_path();let mut missing=Vec::new();
            while !base.exists(){
                missing.push(base.file_name().ok_or_else(||err("Init path has no existing ancestor"))?.to_os_string());
                base=base.parent().ok_or_else(||err("Init path has no parent"))?;
            }
            let mut resolved=base.canonicalize()?;
            for part in missing.into_iter().rev(){resolved.push(part);}
            Ok(resolved)
        }
    };
    let named=positional.map(resolve).transpose()?;
    let flagged=explicit.map(resolve).transpose()?;
    if let (Some(a),Some(b))=(&named,&flagged){if a!=b{return Err(err("init directory conflicts with --project"));}}
    let chosen=named.or(flagged).unwrap_or(current);
    fs::create_dir_all(&chosen)?;waywr_backend::project_workflow::canonical_project(&chosen).map_err(err)
}

fn ensure_herdr(ready:&Ready)->io::Result<()> {
    let herdr=waywr_backend::herdr::Herdr::new(&ready.herdr);
    if herdr.server_identity().is_ok(){return Ok(());}
    if ready.herdr.exists(){return Err(err("Configured Herdr socket exists but its server identity is unavailable"));}
    if env::var("HERDR_ENV").ok().as_deref()==Some("1"){
        return Err(err("Invoking Herdr pane has no reachable configured server"));
    }
    Command::new("herdr").arg("server").env("HERDR_SOCKET_PATH",&ready.herdr)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let until=Instant::now()+Duration::from_secs(10);
    while Instant::now()<until{
        if herdr.server_identity().is_ok(){return Ok(());}
        thread::sleep(Duration::from_millis(100));
    }
    Err(err("Headless Herdr server did not become ready; no UI tab was created"))
}

pub fn launch(root:&Path,manifest:&Value,args:&[String])->io::Result<()> {
    let project=selected_project(args)?;
    let mut ready=if let Some(ready)=prepare(root,manifest,args,false)?{ready}else{
        let approved=if args.iter().any(|arg|arg=="--yes"){true}else{
            eprint!("Initialize Wayward Wrangler for {}? [y/N] ",project.display());
            io::stderr().flush()?;let mut response=String::new();io::stdin().read_line(&mut response)?;
            matches!(response.trim().to_ascii_lowercase().as_str(),"y"|"yes")
        };
        if !approved{return Err(err("Project setup declined"));}
        prepare(root,manifest,args,true)?.ok_or_else(||err("Project setup did not complete"))?
    };
    if manifest["release_id"] != ready.release {
        let recovery = waywr_backend::session_store::Session::open_existing(
            &ready.project, &ready.state, &ready.key, &ready.release,
        ).and_then(|session| session.reconcile_blocked_coordinators());
        if let Err(reason) = recovery {
            eprintln!("waywr: Coordinator recovery could not finish: {reason}");
        }
    }
    if session_resume(args){
        let until=Instant::now()+Duration::from_secs(40);
        loop{
            // A previous exit may close its socket after the readiness read.
            // Retry only read-only preparation, within the existing bound. A
            // possibly delivered mutation below still retains its exact ID and
            // reports uncertainty; it is never replaced by this retry loop.
            let snapshot=match ensure_service(root,&mut ready).and_then(|()|
                phase(&mut session(ready.ipc.to_str().ok_or_else(||err("Non-UTF8 IPC"))?,&ready.key,&ready.release,"command")?)){
                Ok(snapshot)=>snapshot,
                Err(error) if matches!(error.kind(),io::ErrorKind::ConnectionReset|io::ErrorKind::ConnectionRefused|io::ErrorKind::NotFound|io::ErrorKind::UnexpectedEof|io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock|io::ErrorKind::Interrupted) && Instant::now()<until=>{
                    thread::sleep(Duration::from_millis(100));continue;
                },Err(error)=>return Err(error),
            };
            let id=format!("resume-{}",random_token().map_err(err)?);
            let command=json!({"command_id":id,"action":"resume_session",
                "expected_state_revision":snapshot["state_revision"],"payload":{}});
            let result=request_service(&ready,"command",command).map_err(|error|err(format!(
                "Resume delivery uncertain for command {id}: {error}. Inspect this command ID before another attempt")))?;
            if result["status"]=="accepted" || result["code"]=="already_running"{break;}
            if (result["code"]=="stale_state" || result["code"]=="service_stopping") && Instant::now()<until{
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            return Err(err(format!("Resume requires attention: {result}")));
        }
    }
    if !ready.herdr.as_os_str().is_empty(){ensure_herdr(&ready)?;}
    let pane=if ready.herdr.as_os_str().is_empty(){None}
        else if env::var("HERDR_ENV").ok().as_deref()==Some("1"){
        let inherited=env::var("HERDR_SOCKET_PATH").map_err(|_|err("Herdr pane lacks socket identity"))?;
        if Path::new(&inherited)!=ready.herdr{return Err(err("Invoking Herdr pane belongs to a different server"));}
        Some(json!({"pane_id":env::var("HERDR_PANE_ID").map_err(|_|err("Herdr pane lacks pane ID"))?,
            "tab_id":env::var("HERDR_TAB_ID").map_err(|_|err("Herdr pane lacks tab ID"))?,
            "workspace_id":env::var("HERDR_WORKSPACE_ID").map_err(|_|err("Herdr pane lacks workspace ID"))?}))
    }else{None};
    let attached=attach_terminal(&ready,pane.unwrap_or(Value::Null))?;
    if attached["status"]!="attached"{return Err(err(format!("UI attachment refused: {attached}")));}
    let outbox=ready.state.join("session/outbox");
    run_ui(ready.ipc.to_string_lossy().into_owned(),ready.key,ready.release,
        ready.project.file_name().unwrap_or_default().to_string_lossy().into_owned(),outbox,None,Some(ready.project))
}

pub fn backend_info(root:&Path,manifest:&Value)->io::Result<()> {
    if manifest["backend_kind"]!="rust" || manifest["protocol_major"]!=1 ||
        manifest["frontend"]!=env!("CARGO_PKG_VERSION") || manifest["backend"]!="0.1.0"{
        return Err(err("Rust release manifest/version mismatch"));
    }
    for binary in ["waywr","waywr-service","waywr-runner"]{
        if !root.join("bin").join(binary).is_file(){return Err(err(format!("Missing Rust release binary: {binary}")));}
    }
    println!("{}",json!({"release_id":manifest["release_id"],"frontend":env!("CARGO_PKG_VERSION"),
        "backend":"0.1.0","backend_kind":"rust","protocol_major":1}));
    Ok(())
}

#[cfg(test)]
mod registry_tests {
    use super::*;
    #[test]
    fn only_preclaim_refusals_from_a_compatible_service_are_retryable() {
        let state=Path::new("/fixture/state");
        let mut error=json!({"code":"invalid_request","execution_state":"not_applicable",
            "message":"Already owned: /fixture/state/supervision/fence.lock"});
        assert!(attachment_can_retry(state,&error));
        assert!(!attachment_can_retry(Path::new("/another/state"),&error));
        error["message"]=json!("Project UI is already attached in another terminal");
        assert!(!attachment_can_retry(state,&error));
        assert!(!attachment_can_retry(state,&json!({"code":"busy","execution_state":"unknown"})));
        assert!(attachment_can_retry(state,&json!({"code":"busy","execution_state":"not_accepted"})));
    }
    #[test]
    fn launcher_attaches_to_running_project_after_temporary_fence_contention() {
        use waywr_backend::session_service::{Config, Service};
        let temp = tempfile::tempdir().unwrap();
        let ready = Ready {
            project: temp.path().into(), state: temp.path().join(".waywr/state"),
            ipc: temp.path().join("runtime/service.sock"), key: "a".repeat(32),
            release: "isolated-attach".into(), herdr: PathBuf::new(), unit: String::new(),
        };
        write(&ready.state.join("state-contract.json"), &json!({"schema_version":1,
            "state_schema":3,"execution_host":"systemd-user-v1","project_key":ready.key}), true).unwrap();
        let executable = env::current_exe().unwrap();
        let service = std::sync::Arc::new(Service::new(Config {
            project: ready.project.clone(), state: ready.state.clone(), ipc: ready.ipc.clone(),
            key: ready.key.clone(), release: ready.release.clone(), herdr_socket: PathBuf::new(),
            frontend: executable.clone(), runner: executable,
        }).unwrap());
        let owner = thread::spawn(move || service.serve());
        let deadline = Instant::now() + Duration::from_secs(3);
        while !ready.ipc.exists() {
            if owner.is_finished() { panic!("Isolated service exited during startup: {:?}", owner.join()); }
            assert!(Instant::now() < deadline, "Isolated service socket did not become ready");
            thread::sleep(Duration::from_millis(5));
        }
        let fence = FileLock::exclusive(&ready.state.join("supervision/fence.lock")).unwrap();
        let release = thread::spawn(move || { thread::sleep(Duration::from_millis(450)); drop(fence); });
        let attached = attach_terminal(&ready,Value::Null);
        release.join().unwrap();
        if attached.is_ok() {
            let again = attach_terminal(&ready,Value::Null).unwrap();
            assert_eq!(again["reconnected"],true);
            assert_eq!(again["token"],attached.as_ref().unwrap()["token"]);
            let conflict = attach_terminal(&ready,json!({"pane_id":"different"})).unwrap_err();
            assert!(conflict.to_string().contains("already attached"));
        }
        let snap = request_service(&ready,"snapshot",json!({})).unwrap();
        request_service(&ready,"command",json!({"command_id":"stop-fixture","action":"stop_session",
            "expected_state_revision":snap["state_revision"],"payload":{}})).unwrap();
        owner.join().unwrap().unwrap();
        let claim = attached.expect("A temporary project lock prevented opening the TUI");
        assert_eq!(claim["status"], "attached");
        assert_eq!(read(&ready.state.join("session/ui-current.json")).unwrap()["token"],claim["token"]);
        assert_eq!(fs::read_dir(ready.state.join("session/ui-claims")).unwrap().count(),1);
    }
    #[test]
    fn handover_checks_actual_executable_and_exact_project_command_for_portable_pairs(){
        let ready=Ready{project:"/fixture/project".into(),state:"/fixture/project/.waywr/state".into(),key:"a".repeat(32),
            release:"new-build".into(),ipc:"/fixture/run/project.sock".into(),herdr:PathBuf::new(),unit:"fixture.service".into()};
        let mut previous=ready.clone();previous.release="old-build".into();
        let root=Path::new("/fixture/temporary-pair");
        let command=service_command(root,&previous);
        let arguments=command.iter().flat_map(|s|s.as_bytes().iter().copied().chain([0])).collect::<Vec<_>>();
        let executable=root.join("bin/waywr-service");
        assert_eq!(previous_service_root(&ready,"old-build",&arguments,&executable).unwrap(),root);
        let deleted=PathBuf::from(format!("{} (deleted)",executable.display()));
        assert_eq!(previous_service_root(&ready,"old-build",&arguments,&deleted).unwrap(),root);
        assert!(previous_service_root(&ready,"old-build",&arguments,Path::new("/fixture/unrelated-program")).is_err());
        let mut other=ready.clone();other.project="/fixture/other-project".into();
        assert!(previous_service_root(&other,"old-build",&arguments,&executable).is_err());
        other=ready.clone();other.state="/fixture/other-state".into();
        assert!(previous_service_root(&other,"old-build",&arguments,&executable).is_err());
        other=ready.clone();other.ipc="/fixture/run/other.sock".into();
        assert!(previous_service_root(&other,"old-build",&arguments,&executable).is_err());
        assert!(previous_service_root(&ready,"wrong-build",&arguments,&executable).is_err());
    }
    #[test]
    fn ordinary_init_prompts_for_branch_and_start_and_warns_about_primary() {
        let d=tempfile::tempdir().unwrap();
        let mut output=Vec::new();
        let pair=prompt_project_defaults(d.path(),&mut &b"main\n\n\n\n\n"[..],&mut output).unwrap();
        assert_eq!(pair,("waywr-work".into(),"HEAD".into(),"main".into()));
        assert!(String::from_utf8(output).unwrap().contains("advance main directly"));
        waywr_backend::project_workflow::initialize_git(d.path(),&pair.0,&pair.1).unwrap();
        let observed=waywr_backend::project_workflow::detect(d.path());
        assert_eq!(observed["branch"],"main");
        assert!(observed["head"].is_string());
        assert_eq!(observed["branches"]["waywr-work"],observed["head"]);
        assert_eq!(observed["dirty"],"");
    }
    #[test]fn normal_init_has_live_profile_without_seeded_requests_or_fake_workflow(){
        let d=tempfile::tempdir().unwrap();init_project(d.path()).unwrap();let root=d.path().join(".waywr");let p=read(&root.join("coordinator.json")).unwrap();assert_eq!(p["schema_version"],3);assert_eq!(p["coordinator"],"default");assert!(waywr_backend::provider_selection::Preferences::parse(&p).is_ok());assert!(!root.join("workflow.toml").exists());assert!(!root.join("state/state.sqlite").exists());
        let conflict=tempfile::tempdir().unwrap();fs::create_dir(conflict.path().join(".waywr")).unwrap();fs::write(conflict.path().join(".waywr/unrelated"),"preserve").unwrap();assert!(init_project(conflict.path()).is_err());assert!(!conflict.path().join(".waywr/project.toml").exists());
    }
    #[test]fn canonical_registry_relocation_preserves_other_projects_and_refuses_divergence(){
        let d=tempfile::tempdir().unwrap();let registry=d.path().join("registry");fs::create_dir(&registry).unwrap();let key="a".repeat(32);let project=d.path().join("project");let old=project.join(".wayward-wrangler/state");let new=project.join(".waywr/state");let args=vec!["--registry-dir".into(),registry.to_string_lossy().into_owned()];let file=registry.join("locations.json");let other=json!({"project":"/unrelated","state":"/unrelated/state"});write(&file,&json!({"schema_version":1,"projects":{key.clone():{"project":project,"state":old},"other":other}}),false).unwrap();relocate_registration(&project,&old,&new,&key,&args).unwrap();let document=read(&file).unwrap();assert_eq!(document["projects"]["other"],other);assert_eq!(document["projects"][&key]["state"],json!(new));assert!(relocate_registration(&project,&old,&new,&key,&args).is_ok());assert!(relocate_registration(&project,&old,&project.join("different"),&key,&args).is_err());assert_eq!(read(&file).unwrap(),document);
    }

    fn fixture() -> (tempfile::TempDir,PathBuf,PathBuf,PathBuf,Vec<String>) {
        let temp=tempfile::tempdir().unwrap();
        let project=temp.path().join("project");fs::create_dir(&project).unwrap();
        let state=project.join(".waywr/state");
        let registry=temp.path().join("registry");fs::create_dir(&registry).unwrap();
        let args=vec!["--registry-dir".into(),registry.to_string_lossy().into_owned()];
        (temp,project,state,registry,args)
    }
    fn old_entry(registry:&Path,state:&Path,old_project:&Path) -> Vec<u8> {
        let contents=serde_json::to_vec(&json!({"schema_version":1,"projects":{
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa":{"project":old_project,"state":state}
        }})).unwrap();
        fs::write(registry.join("locations.json"),&contents).unwrap();
        contents
    }

    #[test]
    fn missing_same_project_state_can_be_reinitialized_without_reusing_old_identity() {
        let (_temp,project,state,registry,args)=fixture();
        old_entry(&registry,&state,&project);
        let new="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        register_project_checked(&project,&state,new,&args,|_|Ok(())).unwrap();
        let index=read(&registry.join("locations.json")).unwrap();
        assert!(index["projects"].get("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_none());
        assert_eq!(index["projects"][new]["project"],json!(project));
        assert_eq!(read(&state.join("project-identity.json")).unwrap()["project_key"],new);
        register_project_checked(&project,&state,new,&args,|_|panic!("No stale owner on repeat")).unwrap();
    }

    #[test]
    fn fresh_local_init_marker_can_be_registered_on_first_attachment() {
        let (_temp,project,state,registry,args)=fixture();
        old_entry(&registry,&state,&project);
        let new="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        write(&state.join("project-identity.json"),
            &json!({"schema_version":1,"project_key":new}),true).unwrap();
        register_project_checked(&project,&state,new,&args,|_|Ok(())).unwrap();
        let index=read(&registry.join("locations.json")).unwrap();
        assert!(index["projects"].get("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_none());
        assert_eq!(index["projects"][new]["state"],json!(state));
    }

    #[test]
    fn existing_state_or_unverified_owner_preserves_old_registration() {
        let (_temp,project,state,registry,args)=fixture();
        let before=old_entry(&registry,&state,&project);
        fs::create_dir_all(&state).unwrap();
        assert!(register_project_checked(&project,&state,"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",&args,
            |_|panic!("State exists")).is_err());
        assert_eq!(fs::read(registry.join("locations.json")).unwrap(),before);
        fs::remove_dir(&state).unwrap();
        assert!(register_project_checked(&project,&state,"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",&args,
            |_|Err(err("Service identity unresolved"))).is_err());
        assert_eq!(fs::read(registry.join("locations.json")).unwrap(),before);
        assert!(!state.exists());
    }

    #[test]
    fn local_marker_plus_execution_evidence_is_not_reclaimed() {
        let (_temp,project,state,registry,args)=fixture();
        let before=old_entry(&registry,&state,&project);
        let new="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        write(&state.join("project-identity.json"),
            &json!({"schema_version":1,"project_key":new}),true).unwrap();
        fs::write(state.join("state.sqlite"),b"retained evidence").unwrap();
        assert!(register_project_checked(&project,&state,new,&args,
            |_|panic!("Execution evidence exists")).is_err());
        assert_eq!(fs::read(registry.join("locations.json")).unwrap(),before);
    }

    #[test]
    fn another_projects_registration_cannot_be_reclaimed() {
        let (_temp,project,state,registry,args)=fixture();
        let before=old_entry(&registry,&state,&registry.join("other-project"));
        assert!(register_project_checked(&project,&state,"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",&args,
            |_|panic!("Different project")).is_err());
        assert_eq!(fs::read(registry.join("locations.json")).unwrap(),before);
        assert!(!state.exists());
    }

    #[test]
    fn malformed_previous_identity_is_not_used_for_service_or_socket_lookup() {
        let (_temp,project,state,registry,args)=fixture();
        let before=serde_json::to_vec(&json!({"schema_version":1,"projects":{
            "../unknown":{"project":project,"state":state}
        }})).unwrap();
        fs::write(registry.join("locations.json"),&before).unwrap();
        assert!(register_project_checked(&project,&state,"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",&args,
            |_|panic!("Malformed identity")).is_err());
        assert_eq!(fs::read(registry.join("locations.json")).unwrap(),before);
    }
}

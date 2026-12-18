//! Provider-neutral process boundary. Models and protocols belong to the runtime.
use crate::execution::{hash_file, read, write, write_bytes};
use serde_json::{json, Value};
use std::{collections::BTreeMap, io::{Read, Write}, path::{Path,PathBuf}, process::{Command,Stdio}};

pub fn entry() -> Result<PathBuf,String> {
    if let Some(path)=std::env::var_os("WAYWR_MODEL_RUNTIME") { return PathBuf::from(path).canonicalize().map_err(|e|e.to_string()); }
    let executable=std::env::current_exe().map_err(|e|e.to_string())?;
    let installed=executable.parent().and_then(Path::parent).ok_or("Application directory missing")?
        .join("resources/model-runtime/bridge.mjs");
    if installed.is_file(){return Ok(installed)}
    // Development discovery is relative to the unbundled executable; never
    // compile a builder's CARGO_MANIFEST_DIR into distributable application data.
    for root in executable.ancestors().skip(1).take(4){
        let path=root.join("model-runtime/dist/bridge.mjs");
        if path.is_file(){return path.canonicalize().map_err(|e|e.to_string())}
    }
    Err("Model runtime missing; build model-runtime first".into())
}
pub fn default_transport() -> Result<Value,String> {
    let config=std::env::var_os("WAYWR_MODELS_CONFIG").map(PathBuf::from).or_else(||{
        let root=std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(||std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".config")))?;
        let path=root.join("waywr/models.json");path.is_file().then_some(path)
    });
    Ok(json!({"entry":"bundled","config":config}))
}
pub fn destination(provider:&str,transport:&Value)->Result<Value,String>{
    if let Some(config)=transport["config"].as_str(){
        let config=read(Path::new(config))?;
        if let Some(p)=config["providers"].as_array().into_iter().flatten().find(|p|p["id"]==provider){
            return Ok(json!({"provider":provider,"api":p["api"],"base_url":p["base_url"],"auth_env":p["auth_env"]}));
        }
    }
    Ok(json!({"provider":provider,"kind":"runtime_builtin"}))
}
pub fn node() -> Result<PathBuf,String>{crate::provider_selection::find_client("node").ok_or("Node >=22.19 is required by the shared model runtime".into())}
fn path<'a>(value:&'a Value,key:&str)->Result<&'a Path,String>{
    let path=Path::new(value[key].as_str().ok_or_else(||format!("Runtime {key} missing"))?);
    if !path.is_absolute(){return Err(format!("Runtime {key} must be absolute"))} Ok(path)
}
// Keep the selected metadata inside the immutable attempt even if a later
// refresh replaces the provider cache while the attempt is queued.
fn cached_model(provider: &str, id: &str) -> Option<Value> {
    if provider.is_empty() || !provider.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { return None; }
    let root = std::env::var_os("XDG_CACHE_HOME").filter(|p| !p.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))?;
    let file = std::fs::File::open(root.join("waywr/catalog-v1").join(format!("{provider}.json"))).ok()?;
    if file.metadata().ok()?.len() > 4 * 1024 * 1024 { return None; }
    let data: Value = serde_json::from_reader(file.take(4 * 1024 * 1024)).ok()?;
    let model = data["models"].get(id)?;
    Some(json!({"sdk":data["sdk"],"model":model}))
}
pub fn freeze(mut value:Value)->Result<Value,String>{
    let binary=path(&value,"binary")?.canonicalize().map_err(|e|e.to_string())?;
    let entry=if value["transport"]["entry"]=="bundled"{entry()?}else{path(&value["transport"],"entry")?.to_path_buf()}
        .canonicalize().map_err(|e|e.to_string())?;
    let config=value["transport"]["config"].as_str().map(PathBuf::from);
    if config.as_ref().is_some_and(|p|!p.is_absolute()){return Err("Model configuration must be absolute".into())}
    let config_hash=config.as_ref().map(|p|hash_file(p)).transpose()?;
    let route=destination(value["provider"].as_str().ok_or("Provider missing")?,&value["transport"])?;
    if value["transport"]["destination"]!=route{return Err("Provider destination changed or is not saved; save the profile in F3 before new work".into())}
    if config_hash!=config.as_ref().map(|p|hash_file(p)).transpose()?{return Err("Model configuration changed during preparation".into())}
    value["client"]=json!({"provider":value["provider"],"locator":value["binary"],"binary":binary,"sha256":hash_file(&binary)?});
    value["runtime"]=json!({"protocol":1,"entry":entry,"sha256":hash_file(&entry)?,
        "config_sha256":config_hash,"config":config});
    if route["kind"] == "runtime_builtin" && value["transport"]["entry"] == "bundled" {
        if let Some(model) = cached_model(value["provider"].as_str().unwrap_or(""), value["model"].as_str().unwrap_or("")) {
            value["runtime"]["catalog_model"] = model;
        }
    }
    Ok(value)
}
pub fn preflight(value:&Value)->Result<(),String>{
    if let Some(reason)=value["client_error"].as_str(){return Err(reason.into())}
    for (v,key) in [(&value["client"],"binary"),(&value["runtime"],"entry")] {
        if hash_file(path(v,key)?)? != v["sha256"] {return Err("Runtime executable changed after preparation; retain this attempt and prepare new work".into())}
    }
    if value["runtime"]["protocol"]!=1{return Err("Missing shared model-runtime contract; reconfigure the old native profile".into())}
    if let Some(config)=value["runtime"]["config"].as_str(){
        if hash_file(Path::new(config))?!=value["runtime"]["config_sha256"]{return Err("Model configuration changed after preparation".into())}
    }
    Ok(())
}
pub fn describe(binary:&Path,transport:&Value)->Result<Value,String>{
    let v=catalog_command(binary,transport,"describe",json!({"config":transport["config"]}))?;
    if v["protocol"]!=1||!v["models"].is_array(){return Err("Unsupported runtime catalog".into())} Ok(v)
}
pub fn refresh_catalog(provider:&str, config:Option<&str>)->Result<String,String>{
    let result=catalog_command(&node()?, &json!({"entry":"bundled"}),"refresh",json!({"provider":provider,"config":config}))?;
    result["message"].as_str().map(str::to_owned).ok_or_else(|| "Missing catalog refresh result".into())
}
fn catalog_command(binary:&Path,transport:&Value,action:&str,input:Value)->Result<Value,String>{
    let entry=if transport["entry"]=="bundled"{entry()?}else{path(transport,"entry")?.to_path_buf()};
    let mut child=Command::new("timeout").arg("8s").arg(binary).arg(entry).arg(action)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e|e.to_string())?;
    let input=serde_json::to_vec(&input).map_err(|e|e.to_string())?;
    child.stdin.take().ok_or("Runtime stdin missing")?.write_all(&input).map_err(|e|e.to_string())?;
    let output=child.wait_with_output().map_err(|e|e.to_string())?;
    if !output.status.success(){return Err(format!("Model catalog unavailable: {}",String::from_utf8_lossy(&output.stderr).chars().take(500).collect::<String>()))}
    if output.stdout.len()>1024*1024{return Err("Runtime catalog exceeds 1 MiB".into())}
    serde_json::from_slice(&output.stdout).map_err(|e|e.to_string())
}
pub fn initial_preferences()->Result<Value,String>{
    let binary=node()?;let transport=default_transport()?;
    let catalog=describe(&binary,&transport)?;
    preferences_from_catalog(&catalog)
}
pub fn preferences_from_catalog(catalog:&Value)->Result<Value,String>{
    let binary=node()?;let mut transport=default_transport()?;
    let selected=&catalog["default"];
    transport["destination"]=destination(selected["provider"].as_str().ok_or("Catalog has no default provider")?,&transport)?;
    let mut options=json!({});
    if let Some(level)=catalog["models"].as_array().into_iter().flatten().find(|m|m["provider"]==selected["provider"]&&m["model"]==selected["model"]).and_then(|m|m["thinking_default"].as_str()){options["reasoning"]=json!(level);}
    let profile=json!({"provider":selected["provider"],"model":selected["model"],"binary":binary,
        "effort":"provider_default","options":options,"transport":transport,"context_bytes":98304});
    Ok(json!({"schema_version":3,"profile":"development-profiles-v1","profiles":{"default":profile},
        "coordinator":"default","worker_default":"default","roles":{
            "coordinator":{"default":"default","allowed":["default"]},"implementation":{"default":"default","allowed":["default"]},
            "review":{"default":"default","allowed":["default"]},"qa":{"default":"default","allowed":["default"]}},"fallback":{"coordinator":[],"implementation":[],"review":[],"qa":[]},
        "concurrency":2,"dependency_network":true,"main_policy":"checked-fast-forward","quality_preference":""}))
}
pub fn prepare(directory:&Path,packet:&Value,instruction:&str)->Result<(Vec<String>,BTreeMap<String,String>),String>{
    let p=&packet["execution"];preflight(p)?;
    if packet["operation_kind"]=="development-worker"{crate::development::worker_write_roots(packet)?;}
    if packet["context_delivery"]["version"]==1{crate::development_context::diagnose(packet,directory)?;}
    let snapshot=if let Some(config)=p["runtime"]["config"].as_str(){
        let bytes=std::fs::read(config).map_err(|e|e.to_string())?;
        if crate::codec::sha256(&bytes)!=p["runtime"]["config_sha256"]{return Err("Model configuration changed before launch".into())}
        let path=directory.join("model-config.json");write_bytes(&path,&bytes,true)?;Some(path)
    }else{None};
    let control_scope=if packet["operation_kind"]=="conversation"&&directory.join("intent.json").is_file(){
        let intent=read(&directory.join("intent.json"))?;
        json!({"project_key":intent["project_key"],"turn_id":packet["turn_id"],"attempt_id":intent["attempt_id"],"packet_sha256":intent["packet_sha256"]})
    }else{Value::Null};
    let mut request=json!({"protocol":1,"packet":packet,"config":snapshot,"instructions":instruction,"control_scope":control_scope,
        "schema":crate::development::result_schema(packet),"directory":directory});
    if crate::development::assignment_outcome::enabled(packet) {
        request["incomplete_schema"] = crate::development::assignment_outcome::schema();
    }
    write_bytes(&directory.join("prompt.txt"),&serde_json::to_vec(&request).map_err(|e|e.to_string())?,true)?;
    let argv=vec![p["client"]["binary"].as_str().ok_or("Runtime binary missing")?.to_owned(),
        p["runtime"]["entry"].as_str().ok_or("Runtime entry missing")?.to_owned(),"run".into()];
    // Authentication stays in the runtime process. Values never enter packets/evidence.
    let environment=std::env::vars().filter(|(k,_)|crate::adapters::ENV_KEYS.contains(&k.as_str())
        ||k.starts_with("XDG_")||k.ends_with("_API_KEY")||k.ends_with("_AUTH_TOKEN")||k=="GOOGLE_APPLICATION_CREDENTIALS")
        .collect();
    write(&directory.join("execution.json"),&json!({"protocol":1,"argv":argv,"provider":p["provider"],"model":p["model"],"options":p["options"],"runtime":p["runtime"],"boundary":"trusted same-UID runtime; worktrees are not OS isolation"}),true)?;
    Ok((argv,environment))
}
pub fn inspect(v:&Value)->Result<(),String>{
    if !matches!(v["type"].as_str(),Some("runtime.started"|"runtime.text"|"runtime.activity"|"runtime.usage"|"runtime.completed"|"runtime.input")){
        return Err("Unexpected shared-runtime event".into())
    } Ok(())
}
pub fn finish(events:&[Value],packet:&Value,code:Option<i32>)->Result<(Value,Value),String>{
    let finals=events.iter().filter(|e|e["type"]=="runtime.completed").collect::<Vec<_>>();
    if code!=Some(0)||finals.len()!=1||finals[0]["outcome"]!="completed"{return Err(finals.first().and_then(|v|v["reason"].as_str()).unwrap_or("Model runtime did not return one completed result").into())}
    let final_=finals[0];
    if final_["provider"]!=packet["provider"]||final_["model"]!=packet["model"]{return Err("Model runtime changed the selected destination".into())}
    crate::output::validate(&final_["result"],packet)?;
    Ok((final_["result"].clone(),final_["runtime"].clone()))
}
pub fn progress(directory:&Path,event:&Value)->Result<(),String>{
    if matches!(event["type"].as_str(),Some("runtime.started"|"runtime.activity"|"runtime.usage")){
        let file=directory.join("runtime-progress.json");
        let mut value=read(&file).unwrap_or(json!({}));
        match event["type"].as_str() {
            Some("runtime.started")=>value["selection"]=json!({"provider":event["provider"],"model":event["model"],"thinking":event["thinking_level"]}),
            Some("runtime.activity")=>value["activity"]=event.clone(),
            _=>value["usage"]=event["usage"].clone(),
        }
        write(&file,&value,false)?;
    } Ok(())
}

/// Bounded display metadata from one published host attempt, never raw events,
/// packet content or authority. Missing/unreadable telemetry cannot block opening.
pub(crate) fn presentation(state:&Path,directory:&Path,key:&str)->Option<Value> {
    fn small_json(path:&Path)->Option<Value> {
        use std::io::Read;
        let mut data=Vec::new();
        std::fs::File::open(path).ok()?.take(64*1024+1).read_to_end(&mut data).ok()?;
        if data.len()>64*1024{return None;}
        serde_json::from_slice(&data).ok()
    }
    let state=state.canonicalize().ok()?;
    let directory=directory.canonicalize().ok()?;
    if !directory.starts_with(&state){return None;}
    let op=small_json(&directory.join("operation.json"))?;
    if op["schema_version"]!=2 || op["project_key"]!=key{return None;}
    let pointer=small_json(&directory.join("active-host-attempt.json"))?;
    let attempt=pointer["attempt_id"].as_str()?;
    if attempt.len()!=32 || !attempt.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()){return None;}
    let actual=directory.join("attempts").join(attempt).canonicalize().ok()?;
    if !actual.starts_with(&directory){return None;}
    let intent=small_json(&actual.join("intent.json"))?;
    if intent["attempt_id"]!=attempt || !intent["unit"].is_string() || intent["unit"]!=pointer["unit"] ||
        intent["project_key"]!=key || intent["operation_id"]!=op["operation_id"] ||
        intent["packet_sha256"]!=op["packet_sha256"]{return None;}
    let progress=small_json(&actual.join("runtime-progress.json")).unwrap_or(Value::Null);
    let result=small_json(&actual.join("runtime-result.json")).unwrap_or(Value::Null);
    // Native-era evidence has its own format and remains in Inspect.
    if progress.is_null() && result["model_identity"].is_null(){return None;}
    let usage=if result["usage"].is_object(){&result["usage"]}else{&progress["usage"]};
    let mut summary=json!({"schema_version":1,"attempt_id":attempt,"observed_at":crate::execution::now(),
        "provider":op["provider"],"model":op["model"],
        "thinking":result.get("requested_thinking_level").unwrap_or(&progress["selection"]["thinking"]),
        "activity":{"label":progress["activity"]["label"].as_str().map(|s|s.chars().filter(|c|!c.is_control()).take(200).collect::<String>())},
        "usage":{}});
    for field in ["input","output","cacheRead","cacheWrite","context_tokens","context_window"]{
        summary["usage"][field]=usage[field].as_u64().map(Value::from).unwrap_or(Value::Null);
    }
    summary["usage"]["cost"]=usage["cost"].as_f64().filter(|n|n.is_finite()&&*n>=0.).map(Value::from).unwrap_or(Value::Null);
    Some(summary)
}

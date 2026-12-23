import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {mkdtemp, mkdir, rm, writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fixture} from './http-fixture.mjs';

test('assignments exchange scoped messages across SDK calls and process restarts', async () => {
  const root = await mkdtemp(join(tmpdir(), 'waywr-team-'));
  const members = {api:'implementation', ui:'implementation', reviewer:'review', tester:'qa'};
  const sent = text => ({name:'submit_result', args:{summary:text}});
  const send = (to, text) => ({name:'send_assignment_message', args:{to,text}});
  async function run(actor, operation, decide, channel='a'.repeat(64)) {
    const requests = [];
    const http = await fixture('openai-completions', (n, input) => {
      requests.push(input);
      return decide(n,input);
    });
    try {
      const directory = join(root, 'work', operation, 'attempts', 'first');
      await mkdir(directory, {recursive:true});
      const config = join(directory, 'models.json');
      await writeFile(config, JSON.stringify({providers:[{id:'fixture', api:'openai-completions',
        base_url:http.endpoint, models:[{id:'model-outside-core'}]}]}));
      const role = members[actor] || 'coordinator';
      const kind = role === 'implementation' ? 'worker' : role;
      const packet = {development:true, run_id:'work', stage:actor, operation_id:operation, role,
        operation_kind:'development-'+kind, team:{actor,members:Object.fromEntries(Object.entries(members).map(([k,role])=>[k,{role,status:'running'}])),channel}, provider:'fixture',
        model:'model-outside-core', worktree:root, execution:{runtime:{config},options:{temperature:0.2}}};
      const child = spawn(process.execPath,[resolve('dist/bridge.mjs'),'run'], {
        env:{PATH:process.env.PATH, HOME:root}, stdio:['pipe','pipe','pipe']});
      let output='';
      child.stdout.on('data', c=>output+=c);
      child.stderr.resume();
      child.stdin.end(JSON.stringify({packet,directory, instructions:'Use the requested assignment tools.',
        schema:{type:'object',properties:{summary:{type:'string'}},required:['summary']}}));
      assert.equal(await new Promise(done => child.on('close',done)), 0, output);
      return requests;
    } finally { await http.close(); }
  }
  try {
    const api = await run('api','worker-api', n=>n===1?send('ui','Should empty rows be included?'):sent('Asked UI'));
    assert.ok(api[0].tools.some(t=>t.function.name==='send_assignment_message'));
    const ui = await run('ui','worker-ui', n=>n===1?send('api','Exclude empty rows.'):sent('Answered API'));
    assert.match(JSON.stringify(ui[0].messages), /Should empty rows be included/);
    const resumed = await run('api','worker-api-followup', ()=>sent('Used answer'));
    assert.match(JSON.stringify(resumed[0].messages), /Exclude empty rows/);
    const reviewer = await run('reviewer','review-check', n=>n===1?send('tester','Check the empty CSV response.'):sent('Review finding'));
    assert.doesNotMatch(JSON.stringify(reviewer[0].messages), /Exclude empty rows/);
    const tester = await run('tester','qa-check', n=>n===1?send('reviewer','Expected header only; observed no header.'):sent('Recorded QA finding'));
    assert.match(JSON.stringify(tester[0].messages), /Check the empty CSV/);
    assert.ok(!tester[0].tools.some(t=>t.function.name==='bash'));
    // The UI assignment is already in a model call when its peer sends a note.
    const entered = Promise.withResolvers(), release = Promise.withResolvers();
    const running = run('ui','worker-ui-active', async n => {
      if (n !== 1) return sent('Read live input');
      entered.resolve();
      await release.promise;
      return send('api','I am continuing with the interface.');
    });
    await Promise.race([entered.promise,running]);
    try {
      await run('api','worker-contract', n => n===1 ? send('ui','Column name is quantity.') : sent('Contract sent'));
    } finally { release.resolve(); }
    const live = await running;
    assert.doesNotMatch(JSON.stringify(live[0].messages), /Column name is quantity/);
    assert.match(JSON.stringify(live[1].messages), /Column name is quantity/);
    const coord = await run('@coordinator','coordinate', n=>n===1?{name:'read_assignment_messages',args:{after:0}}:sent('Resolve disagreement'));
    assert.match(JSON.stringify(coord.at(-1).messages), /observed no header/);
    const later = await run('tester','qa-new-scope', ()=>sent('Separate scope'),'b'.repeat(64));
    assert.doesNotMatch(JSON.stringify(later[0].messages), /Check the empty CSV/);
  } finally { await rm(root,{recursive:true,force:true}); }
});

test('mail stays bounded, addressed and replayable within one approved scope', async () => {
  const {assignmentMessages} = await import('../assignment-messages.mjs');
  const {readdir} = await import('node:fs/promises');
  const root = await mkdtemp(join(tmpdir(), 'waywr-routes-'));
  const work = join(root,'work');
  const sessions = [];
  async function open(actor, members) {
    const operation = 'worker-'+actor;
    const directory = join(work,operation,'attempts','one');
    await mkdir(directory,{recursive:true});
    const mail = assignmentMessages(directory,{run_id:'work',operation_id:operation,stage:actor,
      development:true,role:'implementation',operation_kind:'development-worker',
      team:{actor,members,channel:'c'.repeat(64)}});
    sessions.push(mail);
    return mail;
  }
  try {
    // The second worker was assigned later; the first worker's directory is frozen.
    const early = await open('early',{});
    assert.equal(await early.incoming(true),undefined);
    assert.deepEqual(await readdir(work),['worker-early']);
    const late = await open('late',{early:{role:'implementation'}});
    const send = (mail,id,to,text) => mail.tools[0].execute(id,{to,text});
    const read = async (mail,after) => JSON.parse((await mail.tools[1].execute('read',{after})).content[0].text);
    await assert.rejects(send(early,'unknown','unrelated','Hello'), /outside/);
    await assert.rejects(send(late,'oversize','early','é'.repeat(513)), /short/);
    for (let i=1;i<=9;i++) await send(late,'call-'+i,'early','Question '+i);
    await send(late,'call-9','early','Question 9');
    await assert.rejects(send(late,'call-9','early','Different'), /identity/);
    assert.doesNotMatch((await early.incoming(true)).content,/Question 1/);
    assert.equal(await early.incoming(),undefined);
    const first=await read(early,0), second=await read(early,first.next);
    assert.equal(first.messages.length,6);
    assert.equal(second.messages.length,3);
    await send(early,'reply','late','Reply to question 9');
    assert.match((await late.incoming()).content,/Reply to question 9/);
  } finally {
    for (const mail of sessions) mail.close();
    await rm(root,{recursive:true,force:true});
  }
});

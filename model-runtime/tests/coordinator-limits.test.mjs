// Run the shipped bridge against a disposable provider. No account credentials.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {mkdtemp,writeFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {once} from 'node:events';

for (const [scenario,status,message,category,kind] of [
  ['rate limit',429,'Too many requests','capacity','rate_limit'],
  ['exhausted quota',429,'insufficient_quota','capacity','quota'],
  ['subscription usage limit',429,'Monthly usage limit reached','capacity','quota'],
  ['expired credentials',401,'Unauthorized','authentication',null],
  ['context overflow',400,'Your input exceeds the context window of this model','context_overflow',null],
  ['connection loss',0,'','provider',null],
  ['truncated output',200,'','output_limit',null],
]) test('coordinator handles '+scenario,async()=>{
  const root=await mkdtemp(join(tmpdir(),'waywr-coordinator-limit-'));
  let calls=0;
  const server=createServer((req,res)=>{
    calls++;
    if (!status) { req.socket.destroy(); return; }
    if (status===200) {
      res.writeHead(200,{'content-type':'text/event-stream'});
      const chunk={id:'fixture',model:'fixture',object:'chat.completion.chunk',choices:[
        {index:0,delta:{role:'assistant',tool_calls:[{index:0,id:'partial',type:'function',function:{name:'submit_result',arguments:'{"unfinished":'}}]},finish_reason:'length'}]};
      res.end('data: '+JSON.stringify(chunk)+'\n\ndata: [DONE]\n\n');
      return;
    }
    res.writeHead(status,{'content-type':'application/json',...(kind==='rate_limit'?{'retry-after':'123'}:{})});
    res.end(JSON.stringify({error:{message:message+' PRIVATE-SENTINEL',code:kind}}));
  });
  try {
    server.listen(0,'127.0.0.1'); await once(server,'listening');
    const config=join(root,'models.json');
    await writeFile(config,JSON.stringify({providers:[{id:'fixture-provider',api:'openai-completions',
      base_url:'http://127.0.0.1:'+server.address().port+'/v1',models:[{id:'fixture'}]}]}));
    const child=spawn(process.execPath,[resolve('dist/bridge.mjs'),'run'],{env:{PATH:process.env.PATH,HOME:root},timeout:8000,killSignal:'SIGKILL'});
    let output=''; child.stdout.on('data',c=>output+=c); child.stderr.resume();
    child.stdin.end(JSON.stringify({directory:root,instructions:'Return a decision',schema:{type:'object',properties:{}},
      packet:{operation_kind:'development-coordinator',provider:'fixture-provider',model:'fixture',execution:{runtime:{config},options:{}}}}));
    assert.equal((await once(child,'close'))[0],3);
    const terminal=JSON.parse(output.trim().split('\n').at(-1));
    assert.equal(terminal.category,category);
    assert.equal(terminal.response_complete,Boolean(status));
    assert.equal(terminal.refusal_kind??null,kind);
    assert.equal(terminal.retry_after_secs,kind==='rate_limit'?123:undefined);
    assert.equal(terminal.result,undefined);
    assert.equal(calls,1);
    assert(!output.includes('PRIVATE-SENTINEL'));
  } finally {
    server.closeAllConnections(); await new Promise(done=>server.close(done));
    await rm(root,{recursive:true,force:true});
  }
});

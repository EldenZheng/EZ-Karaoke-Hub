import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {mkdtemp,writeFile,readFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {request} from 'node:http';
function fetch(url,options={}) {return new Promise((resolve,reject)=>{const req=request(url,{method:options.method||'GET',headers:options.headers},res=>{const chunks=[];res.on('data',c=>chunks.push(c));res.on('end',()=>{const body=Buffer.concat(chunks);resolve({ok:res.statusCode>=200&&res.statusCode<300,status:res.statusCode,headers:{get:k=>res.headers[k]},bytes:async()=>body,text:async()=>body.toString('utf8'),json:async()=>JSON.parse(body.toString('utf8'))});});});req.on('error',reject);req.end(options.body);});}
const dir=await mkdtemp(join(tmpdir(),'ez-karaoke-test-'));
await writeFile(join(dir,'Test song.mp4'),'0123456789');
await writeFile(join(dir,'private.txt'),'not media');
const port=18089,base=`http://127.0.0.1:${port}`;
let output='';
function start(){const p=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--music',dir,'--port',String(port)],{stdio:'pipe',env:{...process.env,LOCALAPPDATA:dir}});p.stdout.on('data',d=>output+=d);p.stderr.on('data',d=>output+=d);return p;}
let child=start();
async function stop(){if(child.exitCode===null&&child.signalCode===null){child.kill();await new Promise(r=>child.once('exit',r));}}
async function waitReady(){let ready=false;for(let i=0;i<80;i++){try{if((await fetch(base)).ok){ready=true;break;}}catch{}await new Promise(r=>setTimeout(r,100));}assert(ready,output);}
const post=(route,data,headers={})=>fetch(base+'/api/'+route,{method:'POST',headers:{'Content-Type':'application/json','X-Hub-Request':'1',...headers},body:JSON.stringify(data)});
try{
  await waitReady();
  let state=await (await fetch(base+'/api/state')).json();assert.equal(state.host,true);assert.equal(state.songs.length,1);
  const logo=await fetch(base+'/logo.png');assert.equal(logo.status,200);assert.equal(logo.headers.get('content-type'),'image/png');assert.deepEqual(await logo.bytes(),await readFile('web/logo.png'));
  const song=state.songs[0].id;
  const range=await fetch(base+'/media/'+song,{headers:{Range:'bytes=2-5'}});assert.equal(range.status,206);assert.equal(await range.text(),'2345');assert.equal(range.headers.get('content-range'),'bytes 2-5/10');
  assert.equal((await fetch(base+'/media/'+song,{headers:{Range:'bytes=20-'}})).status,416);
  assert.equal((await fetch(base+'/media/private.txt')).status,404);
  assert.equal((await post('queue',{song,singer:'Alex'})).status,200);
  assert.equal((await post('queue',{youtube:'M7lc1UVf-VE',title:'YouTube test',singer:'Sam'})).status,200);
  assert.equal((await post('queue',{youtube:'bad'})).status,400);
  state=await (await fetch(base+'/api/state')).json();
  assert.equal((await post('move',{id:state.queue[1].id,to:0,revision:state.revision})).status,200);
  assert.equal((await post('move',{id:state.queue[1].id,to:0,revision:state.revision})).status,409);
  state=await (await fetch(base+'/api/state')).json();assert.equal(state.queue[0].kind,'youtube');
  assert.equal((await post('move',{id:state.queue[1].id,to:0,revision:state.revision})).status,200);
  assert.equal((await post('next',{expected:null})).status,200);
  state=await (await fetch(base+'/api/state')).json();assert.equal(state.current.title,'Test song');assert.equal(state.queue.length,1);
  assert.equal((await post('player',{client:'test-screen',id:state.current.id,seek_serial:state.transport.seek_serial,position:42})).status,200);
  assert.equal((await post('player',{client:'another-screen',id:state.current.id})).status,409);
  assert.equal((await post('control',{action:'volume',value:61})).status,200);
  await stop();child=start();await waitReady();
  state=await (await fetch(base+'/api/state')).json();assert.equal(state.recovered,true);assert.equal(state.current.title,'Test song');assert.equal(state.queue.length,1);assert.equal(state.transport.playing,false);assert.equal(state.transport.position,42);assert.equal(state.transport.volume,61);
  assert.equal((await post('control',{action:'play'})).status,200);
  assert.equal((await post('next',{expected:null})).status,409);
  assert.equal((await post('next',{expected:state.current.id})).status,200);
  state=await (await fetch(base+'/api/state')).json();assert.equal(state.current.kind,'youtube');assert.equal(state.current.source,'M7lc1UVf-VE');assert.equal(state.queue.length,0);
  assert.equal((await post('rescan',{})).status,200);
  assert.equal((await fetch(base+'/host',{headers:{Host:'room.example'}})).status,403);
  assert.equal((await fetch(base+'/screen',{headers:{Host:'room.example'}})).status,403);
  assert.equal((await fetch(base+'/host')).status,200);assert.equal((await fetch(base+'/screen')).status,200);
  for(const path of ['control','move','settings','player'])assert.equal((await post(path,{},{Host:'room.example'})).status,403);
  assert.equal((await post('settings',{room:'Main hall',youtube_key:'test-secret-key'})).status,200);
  assert.equal((await fetch(base+'/api/state',{headers:{Host:'room.example'}})).status,403);
  assert.equal((await post('settings',{youtube_key:''})).status,200);
  assert.equal((await post('search',{query:'x'})).status,400);
  assert.equal((await post('search',{query:'test karaoke',page:'invalid'})).status,400);
  assert.equal((await post('queue',{song},{Origin:'http://untrusted.example'})).status,403);
  assert.equal((await fetch(base+'/api/queue',{method:'POST',body:'{}'})).status,403);
  // Non-local Host headers must not gain operator controls through loopback.
  assert.equal((await post('next',{expected:2},{Host:'room.example'})).status,403);
  assert.equal((await post('folder',{path:dir},{Host:'room.example'})).status,403);
  assert.equal((await post('folder',{path:join(dir,'absent')})).status,400);
  assert.equal((await post('folder',{path:dir})).status,200);
  state=await (await fetch(base+'/api/state')).json();assert.equal(state.current,null);assert.equal(state.songs.length,1);
  console.log('PASS: mixed queue, reorder/stale revision, forced-restart recovery with position and volume, single audience lease, host/guest permissions, key redaction, search input validation, local streaming, logo, and folder refresh.');
}finally{await stop();assert(dir.startsWith(join(tmpdir(),'ez-karaoke-test-')));await rm(dir,{recursive:true,force:true});}


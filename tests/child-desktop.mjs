import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {mkdtemp,writeFile,readFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {request} from 'node:http';
const dir=await mkdtemp(join(tmpdir(),'ez-child-test-')),port=18093,base=`http://127.0.0.1:${port}`;
let host,child;
function call(path,data){return new Promise((resolve,reject)=>{const req=request(base+path,{method:data?'POST':'GET',headers:{'Content-Type':'application/json','X-Hub-Request':'1'}},res=>{let t='';res.on('data',c=>t+=c);res.on('end',()=>resolve({status:res.statusCode,data:JSON.parse(t)}));});req.on('error',reject);req.end(data?JSON.stringify(data):undefined);});}
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn,ms=20000){const start=Date.now();while(Date.now()-start<ms){try{const r=await fn();if(r)return r;}catch{}await sleep(200);}throw Error('Timed out');}
async function stop(p){if(p&&p.exitCode===null&&p.signalCode===null){p.kill();await new Promise(r=>p.once('exit',r));}}
async function startHost(){host=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--music',resolve('.tools/media-qa'),'--port',String(port)],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});await until(async()=>(await call('/api/rooms')).status===200);}
try{
 await startHost();await call('/api/rooms',{action:'create',name:'Desktop test'});
 const room=(await call('/api/rooms')).data.rooms[0],link=base+'/?room='+room.id,route=p=>'/api/'+p+'?room='+room.id;
 await call('/api/rooms',{action:'activate',id:room.id,minutes:5});
 let s=(await call(route('state'))).data;assert(s.songs.length);
 for(let i=0;i<6;i++)assert.equal((await call(route('queue'),{song:s.songs[0].id,singer:'Test'})).status,200);
 await stop(host);const file=join(dir,'EZ Karaoke Hub','room-'+room.id+'.json'),saved=JSON.parse(await readFile(file,'utf8'));saved.deadline=Math.floor(Date.now()/1000)+12;await writeFile(file,JSON.stringify(saved));await startHost();
 child=spawn(resolve(process.env.EZ_TEST_CHILD||'dist/EZ Karaoke Child.exe'),['--connect',link,'--audience'],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});
 await until(async()=>(await call(route('state'))).data.stage_online);
 assert.equal(JSON.parse(await readFile(join(dir,'EZ Karaoke Child','connection.json'),'utf8')).url,link);
 assert.equal((await call(route('control'),{action:'play'})).status,200);
 await until(async()=>{s=(await call(route('state'))).data;return s.transport.position>0.4;});
 assert.equal((await call(route('control'),{action:'audio',value:'left'})).status,200);await sleep(1000);s=(await call(route('state'))).data;assert.equal(s.player_error,'');assert(s.transport.position>0.4);await call(route('control'),{action:'audio',value:'stereo'});
 await until(async()=>{s=(await call(route('state'))).data;return !s.active;});
 assert.equal((await call(route('control'),{action:'play'})).status,403);
 await until(async()=>{s=(await call(route('state'))).data;return s.current===null&&!s.transport.playing;});
 assert(s.queue.length>0,'Expired session must not consume remaining queue');
 const count=s.queue.length;await sleep(1500);assert.equal((await call(route('state'))).data.queue.length,count);
 await stop(child);await sleep(5500);assert.equal((await call(route('state'))).data.stage_online,false);
 child=spawn(resolve(process.env.EZ_TEST_CHILD||'dist/EZ Karaoke Child.exe'),[],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});
 await until(async()=>(await call(route('state'))).data.stage_online);
 assert.equal((await call(route('state'))).data.active,false);
 console.log('PASS: Child EXE pairs, plays real MP4, expiry locks controls and stops after the current song, remaining queue stays saved; relaunch automatically reconnects without a link and does not reset expired time.');
}finally{await stop(child);await stop(host);assert(dir.startsWith(join(tmpdir(),'ez-child-test-')));await rm(dir,{recursive:true,force:true,maxRetries:10,retryDelay:300});}

import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {mkdtemp,writeFile,readFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {request} from 'node:http';
const dir=await mkdtemp(join(tmpdir(),'ez-rooms-test-')),port=18092;
await writeFile(join(dir,'Test.mp4'),'0123456789');
function call(path,data,guest=false){return new Promise((resolve,reject)=>{const req=request('http://127.0.0.1:'+port+path,{method:data?'POST':'GET',headers:{'Content-Type':'application/json','X-Hub-Request':'1',...(guest?{Host:'room.example'}:{})}},res=>{let t='';res.setEncoding('utf8');res.on('data',c=>t+=c);res.on('end',()=>resolve({status:res.statusCode,data:JSON.parse(t)}));});req.on('error',reject);req.end(data?JSON.stringify(data):undefined);});}
let child;function start(){child=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--music',dir,'--port',String(port)],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});}
async function stop(){if(child&&child.exitCode===null){child.kill();await new Promise(r=>child.once('exit',r));}}
async function ready(){for(let i=0;i<80;i++){try{if((await call('/api/rooms')).status===200)return;}catch{}await new Promise(r=>setTimeout(r,100));}throw Error('not ready');}
try{
start();await ready();
assert.equal((await call('/api/rooms',undefined,true)).status,403);
const second=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--port','18099'],{env:{...process.env,LOCALAPPDATA:dir},stdio:['ignore','ignore','pipe']});let diagnostic='';second.stderr.on('data',b=>diagnostic+=b);assert.equal(await new Promise(r=>second.once('exit',r)),1);assert.match(diagnostic,/already running/);
for(const name of ['Room A','Room B'])assert.equal((await call('/api/rooms',{action:'create',name})).status,200);
let rooms=(await call('/api/rooms')).data.rooms;const a=rooms.find(r=>r.name==='Room A'),b=rooms.find(r=>r.name==='Room B');
const route=(path,id=a.id)=>'/api/'+path+'?room='+id;
let state=(await call(route('state'),undefined,true)).data;assert.equal(state.expired,false);assert.equal(state.session_deadline,0);const song=state.songs[0].id;assert.equal(state.folder,undefined);assert.equal(state.join_url,undefined);
assert.equal((await call(route('queue'),{song,singer:'A'},true)).status,403);
assert.equal((await call(route('help'),{},true)).status,200);const helpTime=(await call(route('state'),undefined,true)).data.help_requested;assert(helpTime>0);assert.equal((await call(route('help'),{},true)).status,200);assert.equal((await call(route('state'),undefined,true)).data.help_requested,helpTime);assert.equal((await call(route('state',b.id),undefined,true)).data.help_requested,null);assert.equal((await call('/api/rooms',{action:'help-clear',id:a.id},true)).status,403);
for(const r of rooms)await call('/api/rooms',{action:'activate',id:r.id,minutes:5});
for(let i=0;i<2;i++)assert.equal((await call(route('queue'),{song,singer:'A'},true)).status,200);
assert.equal((await call(route('state',b.id),undefined,true)).data.queue.length,0);
assert.equal((await call(route('settings'),{room:'hack'},true)).status,403);
await call(route('control'),{action:'volume',value:37},true);
assert.equal((await call('/api/rooms',{action:'rename',id:a.id,name:'Renamed room'})).status,200);
assert.equal((await call('/api/rooms',{action:'rename',id:a.id,name:'   '})).status,400);
assert.equal((await call('/api/rooms',{action:'delete',id:a.id})).status,409);
assert.equal((await call(route('control'),{action:'audio',value:'left'},true)).status,200);assert.equal((await call(route('control'),{action:'audio',value:'invalid'},true)).status,400);assert.equal((await call(route('control'),{action:'captions',value:true},true)).status,200);let beforeReload=(await call(route('state'),undefined,true)).data.transport.reload_serial;await call(route('control'),{action:'reload'},true);assert.equal((await call(route('state'),undefined,true)).data.transport.reload_serial,beforeReload+1);
await stop();
const file=join(dir,'EZ Karaoke Hub','room-'+a.id+'.json');const saved=JSON.parse(await readFile(file,'utf8'));saved.deadline=Math.floor(Date.now()/1000)+4;await writeFile(file,JSON.stringify(saved));
start();await ready();assert.equal((await call(route('state'),undefined,true)).data.room,'Renamed room');assert.equal((await call(route('control'),{action:'play'},true)).status,200);
state=(await call(route('state'),undefined,true)).data;assert.equal(state.transport.volume,37);assert.equal(state.transport.audio_mode,'left');assert.equal(state.transport.captions,true);assert.equal(state.help_requested,helpTime);await call('/api/rooms',{action:'help-clear',id:a.id});assert.equal((await call(route('state'),undefined,true)).data.help_requested,null);const current=state.current.id;
await call(route('player'),{client:'test-room-player',id:current,seek_serial:state.transport.seek_serial,position:1},true);
await new Promise(r=>setTimeout(r,4500));
state=(await call(route('state'),undefined,true)).data;assert.equal(state.active,false);assert.equal(state.expired,true);assert(state.session_deadline>0);assert.equal(state.current.id,current);assert.equal(state.transport.playing,true);
for(const path of ['control','next','queue','move'])assert.equal((await call(route(path),{action:'pause',song,expected:current},true)).status,403);
await call(route('player'),{client:'test-room-player',id:current,seek_serial:state.transport.seek_serial,position:5},true);
assert.equal((await call(route('ended'),{client:'test-room-player',expected:current},true)).status,200);
state=(await call(route('state'),undefined,true)).data;assert.equal(state.current,null);assert.equal(state.queue.length,1);assert.equal(state.transport.playing,false);
assert.equal((await call(route('state',b.id),undefined,true)).data.active,true);
await call('/api/rooms',{action:'extend',id:a.id,minutes:1});assert.equal((await call(route('control'),{action:'play'},true)).status,200);
await call('/api/rooms',{action:'deactivate',id:a.id});state=(await call(route('state'),undefined,true)).data;assert.equal(state.current,null);assert.equal(state.active,false);assert.equal(state.expired,false);
assert.equal((await call(route('help'),{},true)).status,200);
assert.equal((await call('/api/rooms',{action:'delete',id:a.id})).status,200);assert.equal((await call(route('state'),undefined,true)).status,404);assert.equal((await call(route('help'),{},true)).status,404);await stop();start();await ready();assert.equal((await call(route('state'),undefined,true)).status,404);assert.equal((await call('/api/rooms')).data.rooms.length,1);
console.log('PASS: help requests persist and are isolated/idempotent, host acknowledgement, safe deletion and stale-link rejection, single host profile lock, persisted audio/captions, reload command,  independent rooms, persisted sessions, host-only config, inactive control rejection, expiry finishes current song without advancing, extension unlocks, deactivation stops immediately.');
}finally{await stop();assert(dir.startsWith(join(tmpdir(),'ez-rooms-test-')));await rm(dir,{recursive:true,force:true});}


// Optional Windows WebView2 integration test. Provide a short playable MP4 folder.
// Runs real host + audience windows with an isolated profile, then closes its process.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {mkdtemp,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {request} from 'node:http';
if(!process.argv[2])throw Error('Usage: node tests/desktop-smoke.mjs PATH_TO_SHORT_MP4_FOLDER');
const profile=await mkdtemp(join(tmpdir(),'ez-youtube-playback-')),port=18099;
const child=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--audience','--music',resolve(process.argv[2]),'--port',String(port)],{env:{...process.env,LOCALAPPDATA:profile},stdio:'ignore'});
function call(path,data){
  return new Promise((resolve,reject)=>{
    const req=request(`http://127.0.0.1:${port}/api/${path}`,{method:data?'POST':'GET',headers:data?{'Content-Type':'application/json','X-Hub-Request':'1'}:{}},res=>{
      let text='';res.setEncoding('utf8');res.on('data',c=>text+=c);
      res.on('end',()=>{if(res.statusCode!==200)return reject(Error(text));try{resolve(JSON.parse(text));}catch(e){reject(e);}});
    });
    req.on('error',reject);req.end(data?JSON.stringify(data):undefined);
  });
}
async function until(predicate,ms=20000){const end=Date.now()+ms;let state;while(Date.now()<end){try{state=await call('state');if(predicate(state))return state;}catch{}await new Promise(r=>setTimeout(r,250));}throw Error('Timed out: '+JSON.stringify(state));}
try{
  let state=await until(s=>s.stage_online);assert(state.songs.length>0);
  await call('queue',{song:state.songs[0].id});
  await call('queue',{youtube:'M7lc1UVf-VE',title:'YouTube API demo'});
  await call('queue',{song:state.songs[0].id});
  await call('control',{action:'play'});
  await until(s=>s.current?.kind==='local'&&s.transport.position>0.5);
  state=await until(s=>s.current?.kind==='youtube'&&(s.transport.position>1||s.player_error),60000);
  assert.equal(state.player_error,'','Live YouTube playback error');
  assert(state.transport.position>1,'YouTube must start without pause/resume');
  await call('next',{expected:state.current.id});
  state=await until(s=>s.current?.kind==='local'&&s.transport.position>0.5);
  assert.equal(state.player_error,'');
  console.log('PASS: real native local -> live YouTube starts without pause/resume -> skip to local playback.');

}finally{
  if(child.exitCode===null&&child.signalCode===null){child.kill();await new Promise(r=>child.once('exit',r));}
  // WebView child processes may release their profile locks after the host exits.
  assert(profile.startsWith(join(tmpdir(),'ez-youtube-playback-')));
  await rm(profile,{recursive:true,force:true,maxRetries:10,retryDelay:500}).catch(()=>console.log('QA profile remains at '+profile));
}

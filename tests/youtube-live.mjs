// Explicit online integration check. No API key, cookies or video downloads.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {mkdtemp,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {request} from 'node:http';
const dir=await mkdtemp(join(tmpdir(),'ez-search-test-')),base='http://127.0.0.1:18094';
const child=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--port','18094'],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});
function call(path,data){return new Promise((resolve,reject)=>{const req=request(base+path,{method:data?'POST':'GET',headers:{'Content-Type':'application/json','X-Hub-Request':'1'}},res=>{let t='';res.on('data',c=>t+=c);res.on('end',()=>resolve({status:res.statusCode,data:JSON.parse(t)}));});req.on('error',reject);req.end(data?JSON.stringify(data):undefined);});}
try{
 for(let i=0;i<80;i++){try{if((await call('/api/state')).status===200)break;}catch{}await new Promise(r=>setTimeout(r,100));}
 assert.equal((await call('/api/state')).data.youtube_enabled,true);
 const query='abba dancing queen karaoke',first=await call('/api/search',{query});assert.equal(first.status,200,JSON.stringify(first.data));assert(first.data.items.length>0);assert(first.data.items.every(v=>/^[\w-]{11}$/.test(v.id)&&v.title));
 assert.deepEqual((await call('/api/search',{query})).data,first.data,'Cached search should match');
 await new Promise(r=>setTimeout(r,2100));
 if(first.data.next_page){const next=await call('/api/search',{query,page:first.data.next_page});assert.equal(next.status,200,JSON.stringify(next.data));assert(next.data.items.length>0);assert.notEqual(next.data.items[0].id,first.data.items[0].id);}
 await new Promise(r=>setTimeout(r,2100));assert.equal((await call('/api/queue',{youtube:'M7lc1UVf-VE'})).status,200);const titled=(await call('/api/state')).data.queue.at(-1);assert(titled.title&&titled.title!=='YouTube karaoke','Automatic title lookup');assert.equal((await call('/api/queue',{youtube:'M7lc1UVf-VE'})).status,200);assert.equal((await call('/api/state')).data.queue.at(-1).title,titled.title,'Cached title lookup');
 console.log('PASS: automatic oEmbed titles and title cache,  live yt-dlp search through host API without key, valid video listings, cache, and next page.');
}finally{if(child.exitCode===null){child.kill();await new Promise(r=>child.once('exit',r));}assert(dir.startsWith(join(tmpdir(),'ez-search-test-')));await rm(dir,{recursive:true,force:true});}

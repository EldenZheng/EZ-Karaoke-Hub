// Exercise real byte ranges beyond 4 GiB without allocating a multi-gigabyte buffer.
import assert from 'node:assert/strict';
import {spawn,execFileSync} from 'node:child_process';
import {mkdtemp,open,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {request} from 'node:http';
const dir=await mkdtemp(join(tmpdir(),'ez-large-media-')),file=join(dir,'Large.mp4'),size=2**32+4096,base='http://127.0.0.1:18098';let host;
const call=(route,headers={})=>new Promise((resolve,reject)=>{const req=request(base+route,{headers},res=>{const chunks=[];res.on('data',b=>chunks.push(b));res.on('end',()=>resolve({status:res.statusCode,headers:res.headers,body:Buffer.concat(chunks)}));});req.on('error',reject);req.end();});
try{
 const video=await open(file,'w');try{if(process.platform==='win32')execFileSync('fsutil.exe',['sparse','setflag',file],{stdio:'pipe',windowsHide:true});await video.truncate(size);await video.write(Buffer.from('START'),0,5,0);await video.write(Buffer.from('END!!'),0,5,size-5);}finally{await video.close();}
 host=spawn(resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--music',dir,'--port','18098'],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});
 let state;for(let n=0;n<100;n++){try{state=JSON.parse((await call('/api/state')).body);break;}catch{}await new Promise(r=>setTimeout(r,100));}assert(state);const route='/media/'+state.songs[0].id;
 const tail=await call(route,{Range:`bytes=${size-5}-${size-1}`});assert.equal(tail.status,206);assert.equal(tail.body.toString(),'END!!');assert.equal(tail.headers['content-range'],`bytes ${size-5}-${size-1}/${size}`);assert.equal(tail.headers['content-length'],'5');
 const suffix=await call(route,{Range:'bytes=-5'});assert.equal(suffix.body.toString(),'END!!');
 // Abort the full response after its headers; an overflowing usize used to advertise 4096 bytes.
 const full=await new Promise((resolve,reject)=>{const req=request(base+route,res=>{resolve({status:res.statusCode,headers:res.headers});res.destroy();req.destroy();});req.on('error',reject);req.end();});assert.equal(full.status,200);assert(full.headers['content-length']===String(size)||full.headers['transfer-encoding']==='chunked',JSON.stringify(full.headers));
 console.log('PASS: video over 4 GiB, 64-bit seek offsets, suffix ranges and non-truncated full-response length.');
}finally{if(host&&host.exitCode===null){host.kill();await new Promise(r=>host.once('exit',r));}assert(dir.startsWith(join(tmpdir(),'ez-large-media-')));await rm(dir,{recursive:true,force:true});}

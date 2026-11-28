// TV-player time-left ticker: hidden with plenty of time, rolling in the last five minutes,
// urgent in the final minute, last-song notice after real expiry, removed again by an extension.
const {chromium}=require('../.tools/ui-check/node_modules/playwright');
const {spawn}=require('node:child_process'),fs=require('node:fs/promises'),os=require('node:os'),path=require('node:path'),assert=require('node:assert/strict');
(async()=>{
 const dir=await fs.mkdtemp(path.join(os.tmpdir(),'ez-ticker-ui-')),base='http://127.0.0.1:18096';let host,browser;
 const call=async(p,data)=>{const r=await fetch(base+p,{method:data?'POST':'GET',headers:{'Content-Type':'application/json','X-Hub-Request':'1'},body:data?JSON.stringify(data):undefined});return{status:r.status,data:await r.json()};};
 const until=async(fn,tries=150)=>{for(let n=0;n<tries;n++){try{if(await fn())return;}catch{}await new Promise(r=>setTimeout(r,100));}throw Error('Condition timed out');};
 try{
  await fs.writeFile(path.join(dir,'Song.mp4'),'fixture');
  host=spawn(path.resolve(process.env.EZ_TEST_HOST||'target/release/ez-karaoke-hub.exe'),['--headless','--music',dir,'--port','18096'],{env:{...process.env,LOCALAPPDATA:dir},stdio:'ignore'});
  await until(async()=>(await call('/api/rooms')).status===200);
  for(const name of ['Long','Five','Last'])await call('/api/rooms',{action:'create',name});
  const rooms=(await call('/api/rooms')).data.rooms,room=name=>rooms.find(r=>r.name===name);
  for(const [name,minutes]of [['Long',60],['Five',5],['Last',1]])assert.equal((await call('/api/rooms',{action:'activate',id:room(name).id,minutes})).status,200);
  // The final-minute room has a song playing so that expiry leaves a last song to finish.
  const last=room('Last').id,song=(await call('/api/state?room='+last)).data.songs[0].id;
  await call('/api/queue?room='+last,{song});await call('/api/control?room='+last,{action:'play'});
  browser=await chromium.launch({executablePath:'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true});
  const open=async(name,language)=>{const context=await browser.newContext({viewport:{width:1280,height:720}});if(language)await context.addInitScript(l=>localStorage.setItem('ez-language',l),language);const page=await context.newPage();await page.goto(base+'/screen?room='+room(name).id);return page;};
  const read=page=>page.evaluate(()=>{const box=document.getElementById('ticker'),span=document.getElementById('ticker-text');return{hidden:box.hidden,urgent:box.classList.contains('urgent'),text:span.textContent,x:span.getBoundingClientRect().x,top:box.getBoundingClientRect().top,height:box.getBoundingClientRect().height};});
  const long=await open('Long'),five=await open('Five'),lastPage=await open('Last','en');
  await until(async()=>!(await read(five)).hidden&&!(await read(lastPage)).hidden);
  await new Promise(r=>setTimeout(r,1200));
  assert.equal((await read(long)).hidden,true,'no ticker with an hour left');
  const a=await read(five);assert.match(a.text,/^Sisa waktu sesi: [34]:\d\d — hubungi staf/);assert.equal(a.urgent,false);assert.equal(a.top,0);assert(a.height<720*0.12,'ticker stays a thin strip');
  await new Promise(r=>setTimeout(r,1500));const b=await read(five);assert(b.x<a.x,'text rolls leftwards');assert.notEqual(b.text,a.text,'countdown advances');
  const c=await read(lastPage);assert.match(c.text,/^Session time left: 0:\d\d — ask staff/);assert.equal(c.urgent,true);
  if(process.env.EZ_TICKER_SHOT)await five.screenshot({path:process.env.EZ_TICKER_SHOT});
  // Real expiry: the playing song is allowed to finish and the ticker announces it.
  await until(async()=>/^Time is up — this is your last song/.test((await read(lastPage)).text),700);
  const d=await read(lastPage);assert.equal(d.hidden,false);assert.equal(d.urgent,true);
  assert.equal((await call('/api/rooms',{action:'extend',id:last,minutes:60})).status,200);
  await until(async()=>(await read(lastPage)).hidden);
  // Deactivated rooms show nothing.
  await call('/api/rooms',{action:'deactivate',id:room('Five').id});await until(async()=>(await read(five)).hidden);
  console.log('PASS: TV ticker hidden with time to spare, rolling ID/EN countdown in the last five minutes, urgent final minute, last-song notice after expiry, cleared by extension and deactivation.');
 }finally{if(browser)await browser.close();if(host&&host.exitCode===null){host.kill();await new Promise(r=>host.once('exit',r));}assert(dir.startsWith(path.join(os.tmpdir(),'ez-ticker-ui-')));await fs.rm(dir,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exit(1);});

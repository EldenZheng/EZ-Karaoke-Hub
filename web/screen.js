'use strict';
const $=id=>document.getElementById(id),client=(()=>{let id;try{id=sessionStorage.getItem('ez-player-id');}catch{}if(!id)id=globalThis.crypto?.randomUUID?.()||Date.now().toString(36)+Math.random().toString(36).slice(2);try{sessionStorage.setItem('ez-player-id',id);}catch{}return id;})();
let reloadSerial=null,audioContext=null,audioRoute=null,appliedCaptions=null;
let state=null,loaded=null,seekSerial=-1,appliedPlaying=null,appliedVolume=null,yt=null,ready=false,loading=false,busy=false,playbackError='',sendingEnd=false;
async function post(path,data){const controller=new AbortController(),timer=setTimeout(()=>controller.abort(),4000);try{const r=await fetch('/api/'+path+location.search,{method:'POST',headers:{'Content-Type':'application/json','X-Hub-Request':'1'},body:JSON.stringify(data),signal:controller.signal});const value=await r.json();if(!r.ok)throw Error(value.error||'Connection lost');return value;}finally{clearTimeout(timer);}}
function notice(text){$('notice').textContent=t(text);$('notice').hidden=!text;}
function pause(){ $('video').pause();if(ready)yt.pauseVideo(); }
function position(){return loaded?.kind==='local'?$('video').currentTime:(ready?yt.getCurrentTime():0);}
function failed(message){playbackError=message;notice(message);}
// Rolling time-left text along the top edge, clear of lyrics: one pass at ten minutes, then the last five minutes and the final song after expiry.
function ticker(){const r=state?.remaining;let text='';
  if(state?.expired){if(state.current&&state.transport.playing)text=t('Time is up — this is your last song. Ask staff to add more time.');}
  else if(state?.active&&typeof r==='number'&&(r<=300||r<=600&&r>570))text=t('Session time left: {time} — ask staff to add more time.',{time:Math.floor(r/60)+':'+String(r%60).padStart(2,'0')});
  $('ticker').hidden=!text;$('ticker').classList.toggle('urgent',!!text&&(state.expired||r<=60));if(text&&$('ticker-text').textContent!==text)$('ticker-text').textContent=text;}
async function ended(){if(!loaded||sendingEnd||!state?.transport.playing)return;const expected=loaded.id;sendingEnd=true;try{await post('ended',{expected,client});}catch(e){notice(e.message);}finally{sendingEnd=false;}}
function youtube(){if(loading)return;loading=true;window.onYouTubeIframeAPIReady=()=>{yt=new YT.Player('youtube',{width:'100%',height:'100%',playerVars:{playsinline:1,origin:location.origin,cc_load_policy:state?.transport.captions?1:0},events:{onReady:()=>{ready=true;if(state?.current?.kind==='youtube'){loaded=null;apply();}else yt.getIframe().hidden=true;},onApiChange:()=>{appliedCaptions=null;applyCaptions();},onStateChange:e=>{if(loaded?.kind!=='youtube')return;if(e.data===0)ended();else if(e.data===5&&state?.transport.playing){appliedPlaying=null;apply();}else if(e.data===1){playbackError='';notice('');}},onError:()=>failed('YouTube cannot play this video. Ask the host to skip it.'),onAutoplayBlocked:()=>failed('Playback is blocked. Press play in the YouTube player.')}});};const script=document.createElement('script');script.src='https://www.youtube.com/iframe_api';script.onerror=()=>{script.remove();loading=false;failed('YouTube could not load. Check the host’s internet connection.');};document.head.append(script);}
function applyCaptions(){if(!ready||appliedCaptions===state?.transport.captions)return;appliedCaptions=state.transport.captions;try{if(appliedCaptions)yt.loadModule?.('captions');else yt.unloadModule?.('captions');}catch{}}
function applyAudio(mode){if(!audioRoute&&mode==='stereo')return;try{if(!audioRoute){audioContext=new AudioContext();audioRoute=channelRouter(audioContext,audioContext.createMediaElementSource($('video')));}audioRoute.setMode(mode);if(state.transport.playing&&audioContext.state==='suspended')audioContext.resume().catch(()=>failed('Audio channel selection needs playback permission. Press play on the TV screen.'));}catch{failed('Audio channel selection is unavailable on this device.');}}
function apply(){if(!state)return;const current=state.current,t=state.transport;if(reloadSerial===null)reloadSerial=t.reload_serial;else if(reloadSerial!==t.reload_serial){pause();location.reload();return;}
  if(ready){yt.getIframe().style.pointerEvents=state.active?'auto':'none';yt.getIframe().tabIndex=state.active?0:-1;}if(!state.active)document.activeElement?.blur?.();
  if((loaded?.id??null)!==(current?.id??null)||(!loaded&&current)){
    pause();$('video').removeAttribute('src');$('video').load();if(ready)yt.stopVideo();$('video').hidden=true;(ready?yt.getIframe():$('youtube')).hidden=true;
    loaded=current?{...current}:null;seekSerial=-1;appliedPlaying=null;appliedVolume=null;appliedCaptions=null;playbackError='';notice('');$('idle').hidden=!!current;
    if(!current)return;
    if(current.kind==='local'){$('video').hidden=false;$('video').src='/media/'+encodeURIComponent(current.source);$('video').onloadedmetadata=()=>{if(loaded?.id===current.id){$('video').currentTime=state.transport.position;seekSerial=state.transport.seek_serial;appliedPlaying=null;apply();}};}
    else{(ready?yt.getIframe():$('youtube')).hidden=false;if(!ready){youtube();return;}// Loading and playing must be one operation: play immediately after cue can be lost.
      seekSerial=t.seek_serial;appliedPlaying=t.playing;appliedVolume=t.volume;yt.setVolume(t.volume);
      const request={videoId:current.source,startSeconds:t.position};
      if(t.playing)yt.loadVideoById(request);else yt.cueVideoById(request);}
  }
  if(!current)return;
  if(current.kind==='youtube'&&!ready)return;
  if(current.kind==='local'&&$('video').readyState<1)return;
  if(seekSerial!==t.seek_serial){if(current.kind==='local')$('video').currentTime=t.position;else yt.seekTo(t.position,true);seekSerial=t.seek_serial;}
  if(current.kind==='local')applyAudio(t.audio_mode||'stereo');else applyCaptions();
  if(appliedVolume!==t.volume){if(current.kind==='local')$('video').volume=t.volume/100;else yt.setVolume(t.volume);appliedVolume=t.volume;}
  if(appliedPlaying!==t.playing){appliedPlaying=t.playing;if(!t.playing)pause();else if(current.kind==='local')$('video').play().catch(()=>failed('Playback was blocked. Ask the host to pause and play again.'));else yt.playVideo();}
}
async function tick(){if(busy)return;busy=true;try{state=await post('player',{client,id:loaded?.id??null,position:position(),seek_serial:seekSerial,error:playbackError});ticker();apply();}catch(e){pause();appliedPlaying=null;$('ticker').hidden=true;notice(e.message);}finally{busy=false;}}
$('video').onended=ended;$('video').onerror=()=>{if(loaded?.kind==='local')failed('This local video is missing or unsupported. Ask the host to refresh the folder or skip it.');};
$('stage').ondblclick=()=>{if(!state?.active)return;if(window.ipc){window.ipc.postMessage('fullscreen-audience');return;}if(document.fullscreenElement)document.exitFullscreen();else document.documentElement.requestFullscreen().catch(()=>notice('Use the host’s Fullscreen audience button.'));};
window.addEventListener('pagehide',()=>{pause();audioContext?.close();});
$('stage').addEventListener('click',()=>audioContext?.resume());
tick();setInterval(tick,500);

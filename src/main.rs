#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)] mod desktop;
#[cfg(windows)] mod client;
mod storage;
mod youtube;
mod routes;
mod rooms;
use serde_json::{json, Value};
use std::{collections::{HashMap, VecDeque}, fs::{self, File}, hash::{Hash, Hasher}, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::{Arc, Mutex}, thread};
use tiny_http::{Header, Request, Response, Server, StatusCode};

#[derive(Clone)]
struct Song { id: String, title: String, path: PathBuf, mime: &'static str }
#[derive(Clone)]
struct Hub {
    root: PathBuf, songs: Arc<HashMap<String, Song>>, queue: VecDeque<Value>, current: Option<Value>, serial: u64,
    settings: PathBuf, join_url: Option<String>, room: String, search: Arc<youtube::Search>,
    staff_code:String, staff_attempt:Option<std::time::Instant>, help_requested:Option<u64>, deleted:bool,
    captions:bool, audio_mode:String, reload_serial:u64,
    deadline: Option<u64>, playing: bool, volume: u64, position: f64, seek_serial: u64, revision: u64, recovered: bool,
    player: String, heartbeat: Option<std::time::Instant>, checkpoint: std::time::Instant, player_error: String, library_error: String,
}
impl Hub {
    fn active(&self)->bool{self.deadline.is_none_or(|d|d>rooms::now())}
    fn save(&self)->std::io::Result<()> {if self.deleted{return Err(std::io::Error::new(std::io::ErrorKind::NotFound,"Room deleted"));}storage::save(&self.settings,&json!({"staff_code":self.staff_code,"help_requested":self.help_requested,"captions":self.captions,"audio_mode":self.audio_mode,"deadline":self.deadline,"music":self.root,"room":self.room,"queue":self.queue,"current":self.current,"serial":self.serial,"volume":self.volume,"position":self.position}))}
    fn stage_online(&self)->bool {self.heartbeat.is_some_and(|t|t.elapsed()<std::time::Duration::from_secs(5))}
    fn view(&self,host:bool)->Value {
        let songs:Vec<Value>=self.songs.values().map(|s|json!({"id":s.id,"title":s.title})).collect();
        let mut result=self.playback_view();result["songs"]=json!(songs);result["host"]=json!(host);result["youtube_enabled"]=json!(youtube::executable().is_some());result["revision"]=json!(self.revision);
        if host {result["folder"]=json!(self.root);result["join_url"]=json!(self.join_url);result["recovered"]=json!(self.recovered);result["player_error"]=json!(self.player_error);result["library_error"]=json!(self.library_error);}
        result
    }
    fn playback_view(&self)->Value{let now=rooms::now();json!({"active":self.deadline.is_none_or(|d|d>now),"expired":self.deadline.is_some_and(|d|d>0&&d<=now),"session_deadline":self.deadline,"help_requested":self.help_requested,"remaining":self.deadline.map(|d|d.saturating_sub(now)),"queue":self.queue,"current":self.current,"room":self.room,"transport":{"playing":self.playing,"volume":self.volume,"position":self.position,"seek_serial":self.seek_serial,"captions":self.captions,"audio_mode":self.audio_mode,"reload_serial":self.reload_serial},"stage_online":self.stage_online()})}
    fn advance(&mut self){self.current=self.queue.pop_front();self.position=0.0;self.seek_serial+=1;self.playing=self.current.is_some();self.recovered=false;self.player_error.clear();}
}
fn audio_mode(saved:&Value)->String{match saved["audio_mode"].as_str(){Some("left")=>"left",Some("right")=>"right",_=>"stereo"}.into()}
fn header(k: &str, v: &str) -> Header { Header::from_bytes(k, v).unwrap() }
fn reply(req: Request, status: u16, body: String, mime: &str) {
    let _ = req.respond(Response::from_string(body).with_status_code(StatusCode(status)).with_header(header("Content-Type", mime)).with_header(header("Cache-Control", "no-store")).with_header(header("X-Content-Type-Options", "nosniff")).with_header(header("Referrer-Policy", "strict-origin-when-cross-origin")));
}
fn error(req: Request, status: u16, msg: &str) { reply(req, status, json!({"error":msg}).to_string(), "application/json"); }
fn get_header(req: &Request, name: &'static str) -> Option<String> { req.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_owned()) }
fn scan(root: &Path) -> std::io::Result<HashMap<String, Song>> {
    fn visit(dir: &Path, root: &Path, out: &mut HashMap<String, Song>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?; let path = entry.path();
            // Do not follow symlinks or Windows junctions outside the selected library.
            let resolved = fs::canonicalize(&path)?;
            if !resolved.starts_with(root) || entry.file_type()?.is_symlink() { continue; }
            #[cfg(windows)] { use std::os::windows::fs::MetadataExt; if entry.metadata()?.file_attributes() & 0x400 != 0 { continue; } }
            if entry.file_type()?.is_dir() { visit(&resolved, root, out)?; continue; }
            let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            let mime = match ext.as_str() { "mp4" | "m4v" => "video/mp4", "webm" => "video/webm", _ => continue };
            let mut hasher = std::collections::hash_map::DefaultHasher::new(); resolved.hash(&mut hasher);
            let id = format!("{:x}", hasher.finish());
            let title = path.file_stem().unwrap_or_default().to_string_lossy().replace('_', " ");
            out.insert(id.clone(), Song { id, title, path: resolved, mime });
        } Ok(())
    }
    let mut songs = HashMap::new(); visit(root, root, &mut songs)?; Ok(songs)
}
fn byte_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let (a,b) = value.strip_prefix("bytes=")?.split_once('-')?;
    if len == 0 || b.contains(',') { return None; }
    if a.is_empty() { let count = b.parse::<u64>().ok()?; return (count > 0).then(|| (len.saturating_sub(count), len-1)); }
    let start = a.parse::<u64>().ok()?;
    let end = if b.is_empty() { len-1 } else { b.parse::<u64>().ok()?.min(len-1) };
    (start <= end && start < len).then_some((start,end))
}
fn media(req: Request, song: Song, root: PathBuf) {
    let Ok(path) = fs::canonicalize(&song.path) else { return error(req,404,"File is no longer available"); };
    if !path.starts_with(root) { return error(req,403,"File outside music folder"); }
    let Ok(mut file) = File::open(path) else { return error(req,404,"Cannot open file"); };
    let Ok(meta) = file.metadata() else { return error(req,500,"Cannot read file"); }; let len=meta.len();
    let range = get_header(&req,"Range");
    let (start,end,status) = if let Some(value) = range {
        match byte_range(&value,len) { Some((a,b)) => (a,b,206), None => { let _=req.respond(Response::empty(StatusCode(416)).with_header(header("Content-Range", &format!("bytes */{len}")))); return; } }
    } else { (0,len.saturating_sub(1),200) };
    let count=if len==0 {0} else {end-start+1};
    if file.seek(SeekFrom::Start(start)).is_err() { return error(req,500,"Cannot seek file"); }
    let mut headers=vec![header("Content-Type",song.mime),header("Accept-Ranges","bytes"),header("X-Content-Type-Options","nosniff")];
    if status==206 { headers.push(header("Content-Range",&format!("bytes {start}-{end}/{len}"))); }
    // Large videos must stream without truncating their length on 32-bit hosts.
    let _=req.respond(Response::new(StatusCode(status),headers,file.take(count),usize::try_from(count).ok(),None));
}
fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    #[cfg(windows)] {let args:Vec<String>=std::env::args().collect();let child=args.iter().any(|a|a=="--child")||std::env::current_exe()?.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().contains("child");if child{let initial=args.iter().position(|a|a=="--connect").and_then(|i|args.get(i+1)).cloned();let profile=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or(std::env::current_dir()?).join("EZ Karaoke Child");return client::run(profile,initial);}}
    let headless=std::env::args().any(|arg|arg=="--headless") || !cfg!(windows);
    let data_dir=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or(std::env::current_dir()?).join("EZ Karaoke Hub");
    fs::create_dir_all(&data_dir)?;
    // Keep one writer per profile, including when another port is requested.
    let profile_lock=File::options().read(true).write(true).create(true).truncate(false).open(data_dir.join("host.lock"))?;
    profile_lock.try_lock().map_err(|_|"This host profile is already running. Use its existing host window; do not start a second server for the same rooms.")?;
    let settings=data_dir.join("settings.json");
    let saved=storage::load(&settings)?;
    let mut root=saved["music"].as_str().map(PathBuf::from).unwrap_or(data_dir.join("music")); let mut port=8080u16;
    if saved["music"].is_null()&&!root.exists(){fs::create_dir_all(&root)?;}
    let mut args=std::env::args().skip(1);
    while let Some(arg)=args.next() { match arg.as_str() {
        "--music"=>root=PathBuf::from(args.next().ok_or("--music needs a folder")?),
        "--port"=>port=args.next().ok_or("--port needs a number")?.parse()?,
        "--headless"=>{},
        "--audience"=>{},
        "--help"=>{println!("ez-karaoke-hub [--music PATH] [--port 8080] [--headless] [--audience]\nWindows: host console by default. --audience opens the TV window too. --headless runs only the LAN server.");return Ok(());},
        _=>return Err(format!("Unknown option: {arg}").into())
    }}
    if !root.exists() && root==PathBuf::from("music") {fs::create_dir_all(&root)?;}
    let root=fs::canonicalize(&root).unwrap_or(root);
    let (songs,library_error)=match scan(&root){Ok(s)=>(s,String::new()),Err(_)=>(HashMap::new(),"Music folder is unavailable. Reconnect the server share or choose a folder in Host settings.".into())};
    println!("EZ Karaoke Hub | {} songs\nFolder: {}\nHost screen: http://localhost:{port}\nGuests: http://<this-server-LAN-IP>:{port}\nPress Ctrl+C to stop.",songs.len(),root.display());
    let join_url=(||{let socket=std::net::UdpSocket::bind("0.0.0.0:0").ok()?;socket.connect("192.0.2.1:80").ok()?;Some(format!("http://{}:{port}",socket.local_addr().ok()?.ip()))})();
    let queue:VecDeque<Value>=saved["queue"].as_array().map(|a|a.iter().take(200).cloned().collect()).unwrap_or_default();
    let current=if saved["current"].is_object(){Some(saved["current"].clone())}else{None};
    let serial=queue.iter().chain(current.iter()).filter_map(|s|s["id"].as_u64()).max().unwrap_or(0).max(saved["serial"].as_u64().unwrap_or(0));
    let recovered=current.is_some()||!queue.is_empty();
    let state=Arc::new(Mutex::new(Hub{root,songs:Arc::new(songs),queue,current,serial,settings,join_url,
        room:saved["room"].as_str().unwrap_or("Selebriti Karaoke").into(),search:Arc::new(youtube::Search::new()),
        staff_code:rooms::new_staff_code(),staff_attempt:None,help_requested:None,deleted:false,captions:saved["captions"].as_bool().unwrap_or(false),audio_mode:audio_mode(&saved),reload_serial:0,deadline:None,playing:false,volume:saved["volume"].as_u64().unwrap_or(80).min(100),position:saved["position"].as_f64().filter(|p|p.is_finite()&&*p>=0.0&&*p<86400.0).unwrap_or(0.0),seek_serial:0,revision:0,recovered,
        player:String::new(),heartbeat:None,checkpoint:std::time::Instant::now(),player_error:String::new(),library_error}));
    let rooms:Arc<rooms::Rooms>=Arc::new(Mutex::new(HashMap::new()));
for entry in fs::read_dir(&data_dir)? {let entry=entry?;let name=entry.file_name().to_string_lossy().to_string();if let Some(id)=name.strip_prefix("room-").and_then(|n|n.strip_suffix(".json")){let v=storage::load(&entry.path())?;let mut h=state.lock().unwrap().clone();h.settings=entry.path();h.help_requested=v["help_requested"].as_u64();h.captions=v["captions"].as_bool().unwrap_or(false);h.audio_mode=audio_mode(&v);h.staff_code=v["staff_code"].as_str().map(str::to_owned).unwrap_or_else(rooms::new_staff_code);h.room=v["room"].as_str().unwrap_or("Room").into();h.deadline=Some(v["deadline"].as_u64().unwrap_or(0));h.queue=v["queue"].as_array().map(|a|a.iter().cloned().collect()).unwrap_or_default();h.current=v["current"].as_object().map(|_|v["current"].clone());h.serial=v["serial"].as_u64().unwrap_or(0);h.position=v["position"].as_f64().filter(|p|p.is_finite()&&*p>=0.0&&*p<86400.0).unwrap_or(0.0);h.volume=v["volume"].as_u64().unwrap_or(80).min(100);h.recovered=h.current.is_some()||!h.queue.is_empty();h.playing=false;h.save()?;rooms.lock().unwrap().insert(id.into(),Arc::new(Mutex::new(h)));}}
let server=Arc::new(Server::http(("0.0.0.0",port))?);
    let workers:Vec<_>=(0..8).map(|_| { let server=server.clone(); let state=state.clone(); let rooms=rooms.clone(); thread::spawn(move||{for req in server.incoming_requests(){rooms::dispatch(req,&state,&rooms);}}) }).collect();
    #[cfg(windows)] if !headless {return desktop::run(port,data_dir.join("WebView"),state,rooms);}
    for worker in workers {let _=worker.join();} Ok(())
}
fn main() {
    if let Err(error)=run(){
        eprintln!("{error}");
        #[cfg(windows)] if !std::env::args().any(|a|a=="--headless"){desktop::show_error(&error.to_string());}
        std::process::exit(1);
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn ranges_support_browser_seeking(){assert_eq!(byte_range("bytes=2-5",10),Some((2,5)));assert_eq!(byte_range("bytes=8-",10),Some((8,9)));assert_eq!(byte_range("bytes=-3",10),Some((7,9)));assert_eq!(byte_range("bytes=0-99",10),Some((0,9)));}
    #[test] fn rejects_invalid_ranges(){for r in ["bytes=10-","bytes=8-2","bytes=-0","bytes=0-1,3-4","bad"]{assert_eq!(byte_range(r,10),None);}assert_eq!(byte_range("bytes=0-",0),None);}
}

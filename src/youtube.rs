use serde_json::{json,Value};
use std::{collections::HashMap, io::Read, path::PathBuf, process::{Command,Stdio}, sync::Mutex, time::{Duration,Instant}};

pub fn executable()->Option<PathBuf>{let dir=std::env::current_exe().ok()?.parent()?.to_owned();[dir.join("tools/yt-dlp.exe"),dir.join("yt-dlp.exe")].into_iter().find(|p|p.is_file())}
fn fetch_title(id:&str)->Option<String>{
    if id.len()!=11||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-'){return None;}
    let response=ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).build()
        .get("https://www.youtube.com/oembed").query("url",&format!("https://www.youtube.com/watch?v={id}")).query("format","json").call().ok()?;
    let mut body=String::new();response.into_reader().take(16384).read_to_string(&mut body).ok()?;
    let v:Value=serde_json::from_str(&body).ok()?;Some(v["title"].as_str()?.chars().take(160).collect())
}
fn terminate(child:&mut std::process::Child){
    // The Windows one-file helper spawns a worker. Stop that worker too, so its
    // inherited stdout pipe cannot keep the result reader blocked after timeout.
    #[cfg(windows)] {use std::os::windows::process::CommandExt;let system=std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(||PathBuf::from("C:/Windows"));let _=Command::new(system.join("System32/taskkill.exe")).args(["/PID",&child.id().to_string(),"/T","/F"]).creation_flags(0x08000000).stdout(Stdio::null()).stderr(Stdio::null()).status();}
    let _=child.kill();let _=child.wait();
}
pub struct Search { cache: Mutex<HashMap<String,(Instant,Value)>>, last: Mutex<Option<Instant>>, running: Mutex<()> }
impl Search {
    pub fn new()->Self{Self{cache:Mutex::new(HashMap::new()),last:Mutex::new(None),running:Mutex::new(())}}
    pub fn title(&self,id:&str)->Option<String>{
        if id.len()!=11||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-'){return None;}
        let key=format!("title:{id}");
        {let mut cache=self.cache.lock().unwrap();cache.retain(|_,(at,_)|at.elapsed()<Duration::from_secs(300));if let Some((_,v))=cache.get(&key){return v.as_str().map(str::to_owned);}}
        let _guard=self.running.try_lock().ok()?;
        {let mut last=self.last.lock().unwrap();if last.is_some_and(|at|at.elapsed()<Duration::from_secs(2)){return None;}*last=Some(Instant::now());}
        let title=fetch_title(id)?;let mut cache=self.cache.lock().unwrap();if cache.len()>=50{let oldest=cache.iter().min_by_key(|(_,v)|v.0).map(|(key,_)|key.clone());if let Some(key)=oldest{cache.remove(&key);}}cache.insert(key,(Instant::now(),json!(title)));Some(title)
    }
    pub fn clear(&self){self.cache.lock().unwrap().clear();}
    pub fn search(&self,query:&str,page:&str)->Result<Value,(u16,&'static str)>{
        let (query,offset)=parameters(query,page)?;
        let key=format!("{query}:{offset}");
        {let mut c=self.cache.lock().unwrap();c.retain(|_,(t,_)|t.elapsed()<Duration::from_secs(300));if let Some((_,v))=c.get(&key){return Ok(v.clone());}}
        let _guard=self.running.try_lock().map_err(|_|(429,"Another search is running. Try again shortly."))?;
        let exe=executable().ok_or((503,"The host is missing tools/yt-dlp.exe. Ask the host to repair the app package."))?;
        {let mut last=self.last.lock().unwrap();if last.is_some_and(|t|t.elapsed()<Duration::from_secs(2)){return Err((429,"Please wait a moment before searching again."));}*last=Some(Instant::now());}
        let mut command=Command::new(exe);
        command.args(["--ignore-config","--flat-playlist","--skip-download","--dump-single-json","--no-warnings","--no-progress","--socket-timeout","10","--retries","1","--extractor-retries","1","--playlist-start",&(offset+1).to_string(),"--playlist-end",&(offset+13).to_string(),"--",&format!("ytsearch{}:{query}",offset+13)]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)] {use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
        let mut child=command.spawn().map_err(|_|(503,"Could not start yt-dlp. Ask the host to repair the app package."))?;
        let stdout=child.stdout.take().unwrap();
        let reader=std::thread::spawn(move||{let mut bytes=Vec::new();stdout.take(4_000_001).read_to_end(&mut bytes).map(|_|bytes)});
        let start=Instant::now();
        let status=loop{match child.try_wait(){Ok(Some(s))=>break Ok(s),Ok(None) if start.elapsed()<Duration::from_secs(30)=>std::thread::sleep(Duration::from_millis(50)),_=>{terminate(&mut child);break Err((504,"YouTube search timed out. Try again or paste a video link."));}}};
        let bytes=reader.join().map_err(|_|(502,"Could not read YouTube results"))?.map_err(|_|(502,"Could not read YouTube results"))?;
        if !status?.success(){return Err((502,"YouTube search failed. Check the host internet connection or update yt-dlp; you can still paste a link."));}
        if bytes.len()>4_000_000{return Err((502,"YouTube search response is too large"));}
        let data:Value=serde_json::from_slice(&bytes).map_err(|_|(502,"Invalid response from yt-dlp"))?;
        let value=results(&data,offset);
        let mut c=self.cache.lock().unwrap();if c.len()>=50{c.clear();}c.insert(key,(Instant::now(),value.clone()));Ok(value)
    }
}
fn parameters(query:&str,page:&str)->Result<(String,usize),(u16,&'static str)>{
    let q=query.trim();if !(2..=120).contains(&q.chars().count())||q.chars().any(char::is_control){return Err((400,"Enter a song or artist name (2-120 characters)."));}
    let offset=if page.is_empty(){0}else{page.parse::<usize>().map_err(|_|(400,"Invalid search page"))?};
    if offset>108||offset%12!=0{return Err((400,"Invalid search page"));}
    Ok((if q.to_lowercase().contains("karaoke"){q.into()}else{format!("{q} karaoke")},offset))
}
fn results(data:&Value,offset:usize)->Value{
    let entries:Vec<&Value>=data["entries"].as_array().into_iter().flatten().collect();
    let items:Vec<Value>=entries.iter().take(12).filter_map(|s|{let id=s["id"].as_str()?;if id.len()!=11||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-'){return None;}Some(json!({"id":id,"title":s["title"].as_str().unwrap_or("YouTube video"),"channel":s["channel"].as_str().or(s["uploader"].as_str()).unwrap_or(""),"thumbnail":format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")}))}).collect();
    json!({"items":items,"next_page":if entries.len()>12&&offset<108{(offset+12).to_string()}else{String::new()}})
}
#[cfg(test)] mod tests{
    use super::*;
    #[test]fn maps_valid_videos_and_paginates(){let mut entries=vec![json!({"id":"M7lc1UVf-VE","title":"Test","channel":"Channel"});13];entries[0]=json!({"id":"invalid"});let r=results(&json!({"entries":entries}),0);assert_eq!(r["items"].as_array().unwrap().len(),11);assert_eq!(r["next_page"],"12");assert_eq!(r["items"][0]["title"],"Test");assert_eq!(results(&json!({"entries":entries}),108)["next_page"],"");}
    #[test]fn validates_queries_and_pages(){assert_eq!(parameters("Artist","").unwrap(),("Artist karaoke".into(),0));assert!(parameters("a","").is_err());for page in ["-1","1","120","abc"]{assert!(parameters("song",page).is_err());}assert!(parameters("song\nname","").is_err());assert!(parameters("--exec stuff","").is_ok());}
}

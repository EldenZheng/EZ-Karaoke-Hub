use super::*;
use std::time::{Duration,Instant};

pub(super) fn handle(mut req:Request,state:&Mutex<Hub>,child:bool){
    if state.lock().unwrap().deleted{return error(req,404,"Room deleted. Ask staff to reconnect this device.");}
    let path=req.url().split('?').next().unwrap_or("/").to_owned();
    let method=req.method().as_str().to_owned();
    let authority=get_header(&req,"Host").unwrap_or_default();let hostname=authority.split(':').next().unwrap_or("");
    let host=child||req.remote_addr().map(|a|a.ip().is_loopback()).unwrap_or(false)&&matches!(hostname,"localhost"|"127.0.0.1");
    if child&&matches!(path.as_str(),"/host"|"/configure"){return error(req,403,"Room configuration is available on the host only.");}
    if child&&matches!(path.as_str(),"/api/settings"|"/api/folder"|"/api/rescan"){return error(req,403,"Only the host configures rooms");}
if child&&method=="POST"&&!matches!(path.as_str(),"/api/player"|"/api/ended"|"/api/staff"|"/api/help")&&!state.lock().unwrap().active(){return error(req,403,"Session expired. Room is inactive.");}
if method=="GET"||method=="HEAD"{
        if matches!(path.as_str(),"/host"|"/screen"|"/configure")&&!host{return error(req,403,"This screen is available on the host computer only.");}
        if path=="/logo.png"{let _=req.respond(Response::from_data(include_bytes!("../web/logo.png").to_vec()).with_header(header("Content-Type","image/png")));return;}
        let asset=match path.as_str(){
            "/" if child=>Some((include_str!("../web/child.html"),"text/html; charset=utf-8")),
            "/configure"=>Some((include_str!("../web/configure.html"),"text/html; charset=utf-8")),
            "/configure.js"=>Some((include_str!("../web/configure.js"),"text/javascript; charset=utf-8")),
            "/"|"/host"=>Some((include_str!("../web/index.html"),"text/html; charset=utf-8")),
            "/child.js"=>Some((include_str!("../web/child.js"),"text/javascript; charset=utf-8")),
            "/child.css"=>Some((include_str!("../web/child.css"),"text/css")),
            "/keyboard.js"=>Some((include_str!("../web/keyboard.js"),"text/javascript; charset=utf-8")),
            "/audio.js"=>Some((include_str!("../web/audio.js"),"text/javascript; charset=utf-8")),
            "/i18n.js"=>Some((include_str!("../web/i18n.js"),"text/javascript; charset=utf-8")),
            "/manager.js"=>Some((include_str!("../web/manager.js"),"text/javascript; charset=utf-8")),
            "/manager.css"=>Some((include_str!("../web/manager.css"),"text/css")),
            "/screen"=>Some((include_str!("../web/screen.html"),"text/html; charset=utf-8")),
            "/app.js"=>Some((include_str!("../web/app.js"),"text/javascript; charset=utf-8")),
            "/screen.js"=>Some((include_str!("../web/screen.js"),"text/javascript; charset=utf-8")),
            "/style.css"=>Some((include_str!("../web/style.css"),"text/css")),_=>None};
        if let Some((body,mime))=asset{return reply(req,200,body.into(),mime);}
        if path=="/api/state"{let mut value=state.lock().unwrap().view(host);if child{value.as_object_mut().unwrap().remove("folder");value.as_object_mut().unwrap().remove("join_url");}return reply(req,200,value.to_string(),"application/json");}
        if let Some(id)=path.strip_prefix("/media/"){let h=state.lock().unwrap();let song=h.songs.get(id).cloned();let root=h.root.clone();drop(h);return match song{Some(s)=>media(req,s,root),None=>error(req,404,"This local song is unavailable. Ask the host to refresh the library.")};}
        return error(req,404,"Not found");
    }
    if method!="POST"{return error(req,405,"Method not allowed");}
    if get_header(&req,"X-Hub-Request").as_deref()!=Some("1"){return error(req,403,"Use the hub interface");}
    if let Some(origin)=get_header(&req,"Origin"){if origin!=format!("http://{authority}"){return error(req,403,"Origin mismatch");}}
    if !matches!(path.as_str(),"/api/queue"|"/api/search")&&!host{return error(req,403,"Only the host can manage playback and settings.");}
    let mut body=String::new();if req.as_reader().take(8193).read_to_string(&mut body).is_err()||body.len()>8192{return error(req,413,"Request too large");}
    let Ok(data)=serde_json::from_str::<Value>(&body)else{return error(req,400,"Invalid JSON");};
    if path=="/api/staff"{
        if !child{return error(req,403,"Room staff authorization required");}
        let mut h=state.lock().unwrap();
        if h.staff_attempt.is_some_and(|t|t.elapsed()<Duration::from_secs(2)){return error(req,429,"Please wait two seconds before trying again.");}
        h.staff_attempt=Some(Instant::now());
        if data["code"].as_str()!=Some(&h.staff_code){return error(req,403,"Incorrect staff code. Ask the host for this room's code.");}
        return reply(req,200,"{}".into(),"application/json");
    }
    if path=="/api/search"{
        let search=state.lock().unwrap().search.clone();
        return match search.search(data["query"].as_str().unwrap_or(""),data["page"].as_str().unwrap_or("")){Ok(v)=>reply(req,200,v.to_string(),"application/json"),Err((code,msg))=>error(req,code,msg)};
    }
    if path=="/api/player"{
        let mut h=state.lock().unwrap();let client=data["client"].as_str().unwrap_or("");
        if client.len()<8||client.len()>80{return error(req,400,"Invalid screen identifier");}
        if h.stage_online()&&h.player!=client{return error(req,409,"Another audience screen is already active.");}
        h.player=client.to_owned();h.heartbeat=Some(Instant::now());
        let same=h.current.as_ref().is_some_and(|s|s["id"]==data["id"]);
        if same&&data["seek_serial"].as_u64()==Some(h.seek_serial){
            if let Some(p)=data["position"].as_f64().filter(|p|p.is_finite()&&*p>=0.0&&*p<86400.0){h.position=p;}
            h.player_error=data["error"].as_str().unwrap_or("").chars().take(200).collect();
            if h.checkpoint.elapsed()>Duration::from_secs(5){if h.save().is_err(){h.player_error="Could not save playback recovery. Check disk access.".into();}h.checkpoint=Instant::now();}
        }
        let value=h.playback_view();drop(h);return reply(req,200,value.to_string(),"application/json");
    }
    // Scan outside the state lock, so playback and guest requests stay responsive.
    let replacement=if path=="/api/folder"{
        let Ok(root)=fs::canonicalize(data["path"].as_str().unwrap_or(""))else{return error(req,400,"Folder unavailable. Enter a local path or accessible network share.");};
        let Ok(songs)=scan(&root)else{return error(req,400,"Cannot read this folder. Check permissions.");};Some((root,songs))
    }else if path=="/api/rescan"{
        let root=state.lock().unwrap().root.clone();let Ok(songs)=scan(&root)else{return error(req,400,"Cannot read the music folder. Check server access.");};Some((root,songs))
    }else{None};
    // Metadata lookup never holds the room lock. A failed lookup still allows queueing.
    let title=if path=="/api/queue"&&data["title"].as_str().unwrap_or("").trim().is_empty(){let search=state.lock().unwrap().search.clone();data["youtube"].as_str().and_then(|id|search.title(id))}else{None};
    let mut h=state.lock().unwrap();let previous=h.clone();
    if h.deleted{return error(req,404,"Room deleted");}
    if child&&!h.active()&&!matches!(path.as_str(),"/api/ended"|"/api/help"){return error(req,403,"Session expired. Room is inactive.");}
    match path.as_str(){
        "/api/help"=>{if !child{return error(req,400,"Open a room to call staff");}if h.help_requested.is_some(){return reply(req,200,"{}".into(),"application/json");}h.help_requested=Some(rooms::now());},
        "/api/queue"=>{
            if h.queue.len()>=200{return error(req,409,"The queue is full. Please try again later.");}
            let singer=data["singer"].as_str().unwrap_or("Guest").trim().chars().take(60).collect::<String>();
            let mut song=if let Some(id)=data["song"].as_str(){match h.songs.get(id){Some(s)=>json!({"kind":"local","source":s.id,"title":s.title}),None=>return error(req,404,"Song unavailable. Refresh the library.")}}
            else{let id=data["youtube"].as_str().unwrap_or("");if id.len()!=11||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-'){return error(req,400,"Invalid YouTube video ID");}let supplied=data["title"].as_str().unwrap_or("").trim();let title=if supplied.is_empty(){title.as_deref().unwrap_or("YouTube karaoke")}else{supplied}.chars().take(160).collect::<String>();json!({"kind":"youtube","source":id,"title":if title.is_empty(){"YouTube karaoke"}else{&title}})};
            h.serial+=1;song["id"]=json!(h.serial);song["singer"]=json!(if singer.is_empty(){"Guest"}else{&singer});h.queue.push_back(song);
        },
        "/api/next"|"/api/ended"=>{
            if h.current.as_ref().map(|s|s["id"].clone()).unwrap_or(Value::Null)!=data["expected"]{return error(req,409,"Playback already changed. Refresh and try again.");}
            if path=="/api/ended"&&(!h.stage_online()||data["client"].as_str()!=Some(&h.player)||!h.playing){return error(req,409,"Stale audience screen event");}
            if child&&!h.active(){h.current=None;h.playing=false;h.position=0.0;}else{h.advance();}
        },
        "/api/remove"=>h.queue.retain(|s|s["id"]!=data["id"]),
        "/api/move"=>{
            if data["revision"].as_u64()!=Some(h.revision){return error(req,409,"Queue changed. Try moving the song again.");}
            let Some(from)=h.queue.iter().position(|s|s["id"]==data["id"])else{return error(req,404,"Song is no longer queued");};
            let Some(to)=data["to"].as_u64().filter(|i|*i<(h.queue.len()as u64))else{return error(req,400,"Invalid queue position");};
            let song=h.queue.remove(from).unwrap();h.queue.insert(to as usize,song);
        },
        "/api/control"=>{
            match data["action"].as_str().unwrap_or(""){
                "play"=>{if h.current.is_none(){h.advance();}h.playing=h.current.is_some();h.recovered=false;},
                "pause"=>h.playing=false,
                "captions"=>h.captions=data["value"].as_bool().unwrap_or(false),
                "audio"=>{let Some(mode)=data["value"].as_str().filter(|m|matches!(*m,"stereo"|"left"|"right"))else{return error(req,400,"Choose stereo, left or right audio");};h.audio_mode=mode.into();},
                "reload"=>{h.reload_serial+=1;h.player_error.clear();},
                "restart"=>{h.position=0.0;h.seek_serial+=1;h.player_error.clear();},
                "volume"=>{let Some(v)=data["value"].as_u64().filter(|v|*v<=100)else{return error(req,400,"Volume must be 0–100");};h.volume=v;},
                _=>return error(req,400,"Unknown playback control")
            }
        },
        "/api/settings"=>{
            if let Some(name)=data["room"].as_str(){let name=name.trim().chars().take(80).collect::<String>();if name.is_empty(){return error(req,400,"Enter a room name");}h.room=name;}
        },
        "/api/folder"|"/api/rescan"=>{
            let (root,songs)=replacement.unwrap();
            if path=="/api/folder"{h.root=root;h.queue.retain(|s|s["kind"]!="local");h.current=None;h.playing=false;h.position=0.0;h.seek_serial+=1;}
            else if h.root!=root{return error(req,409,"Folder changed during scan. Refresh again.");}
            h.songs=Arc::new(songs);h.library_error.clear();
        },
        _=>return error(req,404,"Not found")
    }
    if let Err(_)=h.save(){*h=previous;return error(req,500,"Change not saved. Check free disk space and folder permissions.");}
    if path=="/api/settings"{h.search.clear();}
    if matches!(path.as_str(),"/api/queue"|"/api/next"|"/api/ended"|"/api/remove"|"/api/move"|"/api/folder"){h.revision+=1;}
    drop(h);reply(req,200,"{}".into(),"application/json");
}

use super::*;
pub type Rooms=Mutex<HashMap<String,Arc<Mutex<Hub>>>>;
pub fn new_staff_code()->String{format!("{:08}",rand::random_range(0..100_000_000u32))}
pub fn now()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()}
pub fn dispatch(mut req:Request,base:&Mutex<Hub>,rooms:&Rooms){
 let url=req.url().to_owned();let path=url.split('?').next().unwrap_or("/");
 let admin=req.remote_addr().is_some_and(|a|a.ip().is_loopback())&&get_header(&req,"Host").is_some_and(|h|h.starts_with("localhost:")||h.starts_with("127.0.0.1:"));
 if path=="/host"&&admin{return reply(req,200,include_str!("../web/manager.html").into(),"text/html; charset=utf-8");}
 if path=="/api/rooms"{
 if !admin{return error(req,403,"Host only");}
 if req.method().as_str()=="POST"{
 if get_header(&req,"X-Hub-Request").as_deref()!=Some("1"){return error(req,403,"Use host console");}
 if get_header(&req,"Origin").is_some_and(|o|o!=format!("http://{}",get_header(&req,"Host").unwrap_or_default())){return error(req,403,"Origin mismatch");}
 let mut text=String::new();let _=req.as_reader().take(4096).read_to_string(&mut text);let Ok(d)=serde_json::from_str::<Value>(&text)else{return error(req,400,"Invalid request");};
 let mut all=rooms.lock().unwrap();
 if d["action"]=="create"{
 let name=d["name"].as_str().unwrap_or("").trim();if name.is_empty()||name.chars().count()>60{return error(req,400,"Enter a room name (1-60 characters).");}let id=format!("{:032x}",rand::random::<u128>());let mut h=base.lock().unwrap().clone();h.room=name.to_owned();h.help_requested=None;h.captions=false;h.audio_mode="stereo".into();h.staff_code=new_staff_code();h.queue.clear();h.current=None;h.playing=false;h.deadline=Some(0);h.player.clear();h.heartbeat=None;h.settings=h.settings.with_file_name(format!("room-{id}.json"));
 if h.save().is_err(){return error(req,500,"Cannot save room");}all.insert(id,Arc::new(Mutex::new(h)));
 }else{
 let Some(room)=d["id"].as_str().and_then(|id|all.get(id)).cloned()else{return error(req,404,"Room not found");};let mut h=room.lock().unwrap();let old=h.clone();
 if d["action"]=="delete"{
 if h.active()||h.playing{return error(req,409,"Deactivate the room before deleting it.");}
 if fs::remove_file(&h.settings).is_err(){return error(req,500,"Cannot delete room file");}
 h.deleted=true;all.remove(d["id"].as_str().unwrap());
 }else{
 match d["action"].as_str(){Some("help-clear")=>h.help_requested=None,Some("activate")|Some("extend")=>{let Some(m)=d["minutes"].as_u64().filter(|m|*m>0&&*m<=1440)else{return error(req,400,"Enter 1–1440 minutes");};let start=if d["action"]=="extend"{h.deadline.unwrap_or(0).max(now())}else{now()};h.deadline=Some(start+m*60);},Some("rename")=>{let name=d["name"].as_str().unwrap_or("").trim();if name.is_empty()||name.chars().count()>60{return error(req,400,"Enter a room name (1-60 characters).");}h.room=name.to_owned();},Some("deactivate")=>{h.deadline=Some(0);h.playing=false;h.current=None;h.position=0.0;h.seek_serial+=1;},_=>return error(req,400,"Unknown action")}
 if h.save().is_err(){*h=old;return error(req,500,"Cannot save session");}
 }}}
 let join=base.lock().unwrap().join_url.clone();let all=rooms.lock().unwrap();let list:Vec<Value>=all.iter().map(|(id,r)|{let h=r.lock().unwrap();json!({"id":id,"help_requested":h.help_requested,"staff_code":h.staff_code,"name":h.room,"remaining":h.deadline.unwrap_or(0).saturating_sub(now()),"active":h.active(),"current":h.current,"online":h.stage_online(),"url":format!("{}/?room={id}",join.as_deref().unwrap_or("http://localhost:8080"))})}).collect();return reply(req,200,json!({"rooms":list}).to_string(),"application/json");
 }
 let id=url.split_once('?').and_then(|(_,q)|q.split('&').find_map(|s|s.strip_prefix("room=")));
 if let Some(id)=id{
 let room=rooms.lock().unwrap().get(id).cloned();let Some(room)=room else{return error(req,404,"Unknown room link. Ask the host.");};
 {let shared=base.lock().unwrap();let mut h=room.lock().unwrap();h.songs=shared.songs.clone();h.root=shared.root.clone();if !h.active()&&!h.playing&&h.current.is_some(){h.current=None;h.position=0.0;let _=h.save();}}
 return routes::handle(req,&room,true);
 }
 if !admin&&path.starts_with("/api/"){return error(req,403,"Open the room link supplied by the host.");}
 routes::handle(req,base,false);
}

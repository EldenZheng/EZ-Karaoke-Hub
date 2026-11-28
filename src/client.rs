use std::{path::PathBuf,sync::{Arc,Mutex},time::{Duration,Instant}};
use tao::{dpi::LogicalSize,event::{Event,WindowEvent},event_loop::{ControlFlow,EventLoopBuilder},window::{WindowBuilder,Icon,Fullscreen}};
use wry::WebViewBuilderExtWindows;
enum Command{Connect(String),Connected(String,Result<(),String>),Audience(bool),Staff(String),Authorized(String,String,Result<(),String>)}
fn room_url(input:&str)->Result<url::Url,&'static str>{
    let mut u=url::Url::parse(input.trim()).map_err(|_|"Enter the room connection supplied by the host.")?;
    if !matches!(u.scheme(),"http"|"https")||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some(){return Err("Use the HTTP room connection supplied by your host.");}
    let id=u.query_pairs().find(|(k,_)|k=="room").map(|(_,v)|v.into_owned()).ok_or("The connection must include a room ID.")?;
    if id.len()!=32||!id.bytes().all(|c|c.is_ascii_hexdigit()){return Err("Invalid room ID. Copy the complete connection from the host.");}
    u.set_path("/");u.set_query(Some(&format!("room={id}")));u.set_fragment(None);Ok(u)
}
fn endpoint(u:&url::Url,path:&str)->String{let mut result=u.clone();result.set_path(path);result.into()}
fn check_room(u:&url::Url)->Result<(),String>{
    let r=ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).redirects(0).build().get(&endpoint(u,"/api/state")).call().map_err(|_|"Waiting for the host. Check the network; this app will retry automatically.".to_owned())?;
    let v:serde_json::Value=r.into_json().map_err(|_|"This address did not return a karaoke room.".to_owned())?;
    if !v["active"].is_boolean()||!v["queue"].is_array(){return Err("This address did not return a karaoke room.".into());}Ok(())
}
fn pause(u:&url::Url){let address=endpoint(u,"/api/control");std::thread::spawn(move||{let _=ureq::AgentBuilder::new().timeout(Duration::from_secs(2)).build().post(&address).set("X-Hub-Request","1").send_json(serde_json::json!({"action":"pause"}));});}
fn show_staff(view:&wry::WebView,action:&str){let _=view.evaluate_script(&format!("window.openStaff?.({});",serde_json::to_string(action).unwrap()));}
fn staff_result(view:&wry::WebView,message:&str){let _=view.evaluate_script(&format!("window.staffResult?.({});",serde_json::to_string(message).unwrap()));}
const GUARD:&str="document.addEventListener('contextmenu',e=>e.preventDefault());document.addEventListener('keydown',e=>{if(['F5','F11','F12'].includes(e.key)||(e.ctrlKey&&['r','R','l','L','n','N','w','W','u','U'].includes(e.key))){e.preventDefault();}},true);";

pub fn run(profile:PathBuf,initial:Option<String>)->Result<(),Box<dyn std::error::Error+Send+Sync>>{
    std::fs::create_dir_all(&profile)?;let settings=profile.join("connection.json");let saved=super::storage::load(&settings)?;
    let previous=saved["url"].as_str().unwrap_or("");let startup=initial.or_else(||(!previous.is_empty()).then(||previous.to_owned()));
    let event_loop=EventLoopBuilder::<Command>::with_user_event().build();let proxy=event_loop.create_proxy();
    let icon=Icon::from_rgba(include_bytes!("../web/icon.rgba").to_vec(),64,64)?;
    let window=WindowBuilder::new().with_title("Selebriti — Your karaoke room").with_inner_size(LogicalSize::new(1280.,820.)).with_min_inner_size(LogicalSize::new(400.,500.)).with_window_icon(Some(icon.clone())).build(&event_loop)?;
    let mut context=wry::WebContext::new(Some(profile.join("WebView")));
    let allowed=Arc::new(Mutex::new(None::<String>));let nav=allowed.clone();
    let mut setup=include_str!("../web/connect.html").replace("__I18N_JS__",include_str!("../web/i18n.js")).replace("__SAVED_URL__",&serde_json::to_string(previous)?);
    let webview=wry::WebViewBuilder::new_with_web_context(&mut context).with_html(setup.clone()).with_background_color((247,245,245,255)).with_devtools(false).with_browser_accelerator_keys(false).with_default_context_menus(false).with_initialization_script(GUARD)
      .with_new_window_req_handler(|_,_|wry::NewWindowResponse::Deny)
      .with_navigation_handler(move|url|{let a=nav.lock().unwrap();if url=="about:blank"{a.is_none()}else{a.as_ref().is_some_and(|u|u==&url)}})
      .with_ipc_handler(move|r|{let s=r.body();let command=match s.as_str(){"open-audience"=>Command::Audience(false),"fullscreen-audience"=>Command::Audience(true),_=>if let Some(link)=s.strip_prefix("connect:"){Command::Connect(link.into())}else if let Some(data)=s.strip_prefix("staff:"){Command::Staff(data.into())}else{return}};let _=proxy.send_event(command);}).build(&window)?;
    let mut connection:Option<url::Url>=None;let mut audience:Option<(wry::WebView,tao::window::Window)>=None;
    let event_proxy=event_loop.create_proxy();let mut connecting=false;let mut retry:Option<(String,Instant)>=None;let mut authorizing=false;let mut bound=startup.clone();
    if let Some(link)=startup{let _=event_proxy.send_event(Command::Connect(link));}
    event_loop.run(move|event,target,flow|{
      *flow=retry.as_ref().map(|(_,at)|ControlFlow::WaitUntil(*at)).unwrap_or(ControlFlow::Wait);
      match event{
        Event::MainEventsCleared=>{if retry.as_ref().is_some_and(|(_,at)|Instant::now()>=*at){let (link,_)=retry.take().unwrap();let _=event_proxy.send_event(Command::Connect(link));}},
        Event::UserEvent(Command::Connect(link))=>{
          if connection.is_some()||connecting{return;}if bound.as_ref().is_some_and(|u|u!=&link){return;}retry=None;
          match room_url(&link){Ok(u)=>{connecting=true;let p=event_proxy.clone();std::thread::spawn(move||{let result=check_room(&u);let _=p.send_event(Command::Connected(u.into(),result));});},Err(e)=>{let _=webview.evaluate_script(&format!("window.connectionResult?.({});",serde_json::to_string(e).unwrap()));}}
        },
        Event::UserEvent(Command::Connected(link,result))=>{
          connecting=false;let result=result.and_then(|_|super::storage::save(&settings,&serde_json::json!({"url":link})).map_err(|_|"Could not save the room connection.".to_owned()));
          match result{Ok(())=>{let u=room_url(&link).unwrap();setup=include_str!("../web/connect.html").replace("__I18N_JS__",include_str!("../web/i18n.js")).replace("__SAVED_URL__",&serde_json::to_string(&link).unwrap());*allowed.lock().unwrap()=Some(link.clone());connection=Some(u);bound=Some(link.clone());retry=None;window.set_maximized(true);let _=webview.load_url(&link);let _=event_proxy.send_event(Command::Audience(false));},Err(e)=>{retry=Some((link,Instant::now()+Duration::from_secs(5)));let _=webview.evaluate_script(&format!("window.connectionResult?.({});",serde_json::to_string(&e).unwrap()));}}
        },
        Event::UserEvent(Command::Staff(data))=>{
          if authorizing{return;}let Some(u)=&connection else{return};let Ok(v)=serde_json::from_str::<serde_json::Value>(&data)else{return};let action=v["action"].as_str().unwrap_or("").to_owned();if !matches!(action.as_str(),"exit"|"pair"|"window"|"close-player"){return;}let code=v["code"].as_str().unwrap_or("").to_owned();let address=endpoint(u,"/api/staff");let room=u.to_string();let p=event_proxy.clone();authorizing=true;
          std::thread::spawn(move||{let result=ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).redirects(0).build().post(&address).set("X-Hub-Request","1").send_json(serde_json::json!({"code":code}));let result=match result{Ok(_)=>Ok(()),Err(ureq::Error::Status(429,_))=>Err("Wait two seconds before trying again.".into()),Err(ureq::Error::Status(403,_))=>Err("Incorrect staff code.".into()),Err(_)=>Err("Host unavailable. Restore the connection to authorize this action.".into())};let _=p.send_event(Command::Authorized(room,action,result));});
        },
        Event::UserEvent(Command::Authorized(room,action,result))=>{
          authorizing=false;if connection.as_ref().is_none_or(|u|u.as_str()!=room){return;}if let Err(e)=result{staff_result(&webview,&e);return;}staff_result(&webview,"");
          match action.as_str(){"exit"=>{pause(connection.as_ref().unwrap());*flow=ControlFlow::Exit;},"pair"=>{pause(connection.as_ref().unwrap());audience=None;connection=None;bound=None;*allowed.lock().unwrap()=None;let _=webview.load_html(&setup.replace("if(saved){", "if(false){"));},"window"=>window.set_fullscreen(if window.fullscreen().is_some(){None}else{Some(Fullscreen::Borderless(None))}),"close-player"=>{pause(connection.as_ref().unwrap());audience=None;},_=>{}}
        },
        Event::UserEvent(Command::Audience(fullscreen))=>{
          if let Some(u)=&connection{
            if audience.is_none(){let monitor=window.available_monitors().find(|m|Some(m.clone())!=window.current_monitor());let external=monitor.is_some();let mut builder=WindowBuilder::new().with_title("Selebriti — Room player").with_inner_size(LogicalSize::new(1024.,640.)).with_window_icon(Some(icon.clone()));if let Some(m)=monitor{builder=builder.with_position(m.position()).with_fullscreen(Some(Fullscreen::Borderless(Some(m))));}
              let screen=endpoint(u,"/screen");let target_url=screen.clone();let proxy=event_proxy.clone();
              match builder.build(target){Ok(stage)=>match wry::WebViewBuilder::new_with_web_context(&mut context).with_url(&screen).with_autoplay(true).with_background_color((15,12,12,255)).with_devtools(false).with_browser_accelerator_keys(false).with_default_context_menus(false).with_initialization_script(GUARD).with_new_window_req_handler(|_,_|wry::NewWindowResponse::Deny).with_navigation_handler(move|url|url==target_url).with_ipc_handler(move|r|{if r.body()=="fullscreen-audience"{let _=proxy.send_event(Command::Audience(true));}}).build(&stage){Ok(view)=>{if !external{stage.set_minimized(true);}audience=Some((view,stage));},Err(e)=>super::desktop::show_error(&e.to_string())},Err(e)=>super::desktop::show_error(&e.to_string())}
            }else if let Some((_,stage))=&audience{stage.set_minimized(false);stage.set_focus();}
            if fullscreen{if let Some((_,stage))=&audience{stage.set_fullscreen(if stage.fullscreen().is_some(){None}else{Some(Fullscreen::Borderless(None))});}}
          }
        },
        Event::WindowEvent{event:WindowEvent::CloseRequested,window_id,..}=>{
          if connection.is_none(){if bound.is_none(){*flow=ControlFlow::Exit;}}else{window.set_minimized(false);window.set_focus();show_staff(&webview,if window_id==window.id(){"exit"}else{"close-player"});}
        },_=>{}
      }
    });
}
#[cfg(test)]mod tests{use super::*;#[test]fn only_accepts_room_links(){assert!(room_url("file:///C:/test?room=123").is_err());assert!(room_url("http://host:8080/").is_err());assert!(room_url("http://user:pass@host/?room=0123456789abcdef0123456789abcdef").is_err());assert_eq!(room_url("http://host:8080/?room=0123456789abcdef0123456789abcdef").unwrap().path(),"/");}}

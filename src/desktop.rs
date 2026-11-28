use tao::{dpi::LogicalSize,event::{Event,WindowEvent},event_loop::{ControlFlow,EventLoopBuilder},window::{WindowBuilder,Icon,Fullscreen}};
use tao::platform::windows::WindowExtWindows;
use std::sync::{Arc,Mutex};
#[link(name="user32")] extern "system"{fn MessageBoxW(hwnd:*mut std::ffi::c_void,text:*const u16,title:*const u16,flags:u32)->i32;}
enum Command{Audience,Fullscreen}
/// Closing the host stops the server for every room, so a stray click must not do it.
fn confirm_close(owner:isize,rooms:usize)->bool{
    let text:Vec<u16>=format!("{rooms} ruangan masih dalam sesi. Menutup host menghentikan karaoke di SEMUA ruangan.\nTutup host sekarang?\n\n{rooms} room(s) still in session. Closing the host stops karaoke in EVERY room.\nClose the host now?").encode_utf16().chain(Some(0)).collect();
    let title:Vec<u16>="Selebriti Karaoke".encode_utf16().chain(Some(0)).collect();
    // Yes/No, warning icon, No as the default button; 6 is IDYES.
    unsafe{MessageBoxW(owner as *mut std::ffi::c_void,text.as_ptr(),title.as_ptr(),0x4|0x30|0x100)==6}
}
pub(super) fn run(port:u16,profile:std::path::PathBuf,state:Arc<Mutex<super::Hub>>,rooms:Arc<super::rooms::Rooms>)->Result<(),Box<dyn std::error::Error+Send+Sync>>{
    let event_loop=EventLoopBuilder::<Command>::with_user_event().build();let proxy=event_loop.create_proxy();
    let icon=Icon::from_rgba(include_bytes!("../web/icon.rgba").to_vec(),64,64)?;
    let window=WindowBuilder::new().with_title("Selebriti — Host console").with_inner_size(LogicalSize::new(1200.0,840.0)).with_min_inner_size(LogicalSize::new(400.0,500.0)).with_window_icon(Some(icon.clone())).build(&event_loop)?;
    let mut context=wry::WebContext::new(Some(profile));let origin=format!("http://127.0.0.1:{port}/");let allowed=origin.clone();
    let webview=wry::WebViewBuilder::new_with_web_context(&mut context).with_url(format!("{origin}host")).with_background_color((255,255,255,255))
        .with_navigation_handler(move|url|url.starts_with(&allowed))
        .with_ipc_handler(move|request|{let cmd=match request.body().as_str(){"open-audience"=>Command::Audience,"fullscreen-audience"=>Command::Fullscreen,_=>return};let _=proxy.send_event(cmd);})
        .build(&window)?;
    let mut audience:Option<(wry::WebView,tao::window::Window)>=None;
    if std::env::args().any(|a|a=="--audience"){let _=event_loop.create_proxy().send_event(Command::Audience);}
    event_loop.run(move|event,target,flow|{
        let _=&webview;*flow=ControlFlow::Wait;
        match event{
            Event::UserEvent(command)=>{
                if audience.is_none(){
                    let mut builder=WindowBuilder::new().with_title("Selebriti — Audience screen").with_inner_size(LogicalSize::new(1024.0,640.0)).with_min_inner_size(LogicalSize::new(360.0,300.0)).with_window_icon(Some(icon.clone()));
                    if let Some(monitor)=window.available_monitors().find(|m|Some(m.clone())!=window.current_monitor()){builder=builder.with_position(monitor.position());}
                    match builder.build(target){Ok(stage)=>{
                        let allowed=origin.clone();
                        match wry::WebViewBuilder::new_with_web_context(&mut context).with_url(format!("{origin}screen")).with_background_color((15,12,12,255)).with_autoplay(true).with_navigation_handler(move|url|url.starts_with(&allowed)).build(&stage){Ok(view)=>audience=Some((view,stage)),Err(e)=>show_error(&e.to_string())}
                    },Err(e)=>show_error(&e.to_string())}
                }
                if let Some((_,stage))=&audience{stage.set_focus();if matches!(command,Command::Fullscreen){stage.set_fullscreen(if stage.fullscreen().is_some(){None}else{Some(Fullscreen::Borderless(None))});}}
            },
            Event::WindowEvent{event:WindowEvent::CloseRequested,window_id,..}=>{
                if window_id==window.id(){
                    let busy=rooms.lock().unwrap().values().filter(|r|{let h=r.lock().unwrap();h.active()||h.playing}).count();
                    if busy>0&&!confirm_close(window.hwnd(),busy){return;}
                }
                let mut h=state.lock().unwrap();h.playing=false;h.heartbeat=None;let _=h.save();drop(h);
                if window_id==window.id(){*flow=ControlFlow::Exit;}else if audience.as_ref().is_some_and(|(_,w)|w.id()==window_id){audience=None;}
            },_=>{}
        }
    });
}
pub fn show_error(message:&str){
    let text:Vec<u16>=format!("Could not open Selebriti Karaoke.\n\n{message}\n\nClose any other hub using port 8080. Microsoft Edge WebView2 Runtime is required.").encode_utf16().chain(Some(0)).collect();
    let title:Vec<u16>="Selebriti Karaoke".encode_utf16().chain(Some(0)).collect();unsafe{MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x10);}
}

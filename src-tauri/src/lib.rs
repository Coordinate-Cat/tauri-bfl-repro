use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl};

// ── ObjC helpers (macOS only) ─────────────────────────────────────────────────

#[cfg(target_os = "macos")]
unsafe fn ns_str(obj: *mut objc2::runtime::AnyObject) -> Option<String> {
    use objc2::msg_send;
    if obj.is_null() {
        return None;
    }
    let ptr: *const i8 = msg_send![obj, UTF8String];
    if ptr.is_null() {
        return None;
    }
    Some(std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned())
}

/// Returns (back_entries, current_url) read from WKBackForwardList.
#[cfg(target_os = "macos")]
unsafe fn wk_bfl_snapshot(wk: *mut objc2::runtime::AnyObject) -> (Vec<String>, String) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    let mut back: Vec<String> = Vec::new();
    let mut current = String::new();

    let bfl: *mut AnyObject = msg_send![wk, backForwardList];
    if bfl.is_null() {
        return (back, current);
    }

    let cur_item: *mut AnyObject = msg_send![bfl, currentItem];
    if !cur_item.is_null() {
        let url_obj: *mut AnyObject = msg_send![cur_item, URL];
        if !url_obj.is_null() {
            let abs: *mut AnyObject = msg_send![url_obj, absoluteString];
            if let Some(s) = ns_str(abs) {
                current = s;
            }
        }
    }

    let back_list: *mut AnyObject = msg_send![bfl, backList];
    if !back_list.is_null() {
        let count: usize = msg_send![back_list, count];
        for i in 0..count {
            let item: *mut AnyObject = msg_send![back_list, objectAtIndex: i];
            if item.is_null() {
                continue;
            }
            let url_obj: *mut AnyObject = msg_send![item, URL];
            if url_obj.is_null() {
                continue;
            }
            let abs: *mut AnyObject = msg_send![url_obj, absoluteString];
            if let Some(s) = ns_str(abs) {
                back.push(s);
            }
        }
    }
    (back, current)
}

// ── enable BF swipe gestures ──────────────────────────────────────────────────

#[cfg(target_os = "macos")]
fn enable_bf_gestures(app: &AppHandle) {
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
    if let Some(wv) = app.get_webview("content") {
        let _ = wv.with_webview(|webview| unsafe {
            let wk = webview.inner().cast::<AnyObject>();
            let _: () = msg_send![wk, setAllowsBackForwardNavigationGestures: Bool::YES];
            eprintln!("[setup] setAllowsBackForwardNavigationGestures=YES");
        });
    }
}

// ── IPC commands ──────────────────────────────────────────────────────────────

#[tauri::command]
fn navigate_to(app: AppHandle, url: String) -> Result<(), String> {
    let full = if url.starts_with("http://") || url.starts_with("https://") {
        url
    } else {
        format!("https://{url}")
    };
    let parsed: tauri::Url = full
        .parse()
        .map_err(|e: <tauri::Url as std::str::FromStr>::Err| e.to_string())?;
    let Some(wv) = app.get_webview("content") else {
        return Err("content webview not found".into());
    };
    eprintln!("[navigate_to] {parsed}");
    wv.navigate(parsed).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn go_back(app: AppHandle) {
    let Some(wv) = app.get_webview("content") else {
        return;
    };
    #[cfg(target_os = "macos")]
    {
        use objc2::msg_send;
        use objc2::runtime::{AnyObject, Bool};
        let _ = wv.with_webview(|webview| unsafe {
            let wk = webview.inner().cast::<AnyObject>();
            let can: Bool = msg_send![wk, canGoBack];
            if can.as_bool() {
                let _: *mut AnyObject = msg_send![wk, goBack];
                eprintln!("[go_back] goBack called");
            } else {
                eprintln!("[go_back] canGoBack=false");
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = wv.eval("history.back()");
    }
}

#[tauri::command]
fn go_forward(app: AppHandle) {
    let Some(wv) = app.get_webview("content") else {
        return;
    };
    #[cfg(target_os = "macos")]
    {
        use objc2::msg_send;
        use objc2::runtime::{AnyObject, Bool};
        let _ = wv.with_webview(|webview| unsafe {
            let wk = webview.inner().cast::<AnyObject>();
            let can: Bool = msg_send![wk, canGoForward];
            if can.as_bool() {
                let _: *mut AnyObject = msg_send![wk, goForward];
                eprintln!("[go_forward] goForward called");
            } else {
                eprintln!("[go_forward] canGoForward=false");
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = wv.eval("history.forward()");
    }
}

#[tauri::command]
fn read_bfl(app: AppHandle) {
    let Some(wv) = app.get_webview("content") else {
        return;
    };
    let app2 = app.clone();
    let _ = wv.with_webview(move |webview| {
        let (back, current) = {
            #[cfg(target_os = "macos")]
            {
                use objc2::runtime::AnyObject;
                let wk = webview.inner().cast::<AnyObject>();
                unsafe { wk_bfl_snapshot(wk) }
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = &webview;
                (Vec::<String>::new(), String::new())
            }
        };
        eprintln!("[bfl] current={current}  back={back:?}");
        let _ = app2.emit(
            "bfl-result",
            serde_json::json!({ "back": back, "current": current }),
        );
    });
}

#[tauri::command]
fn notify_content_url(app: AppHandle, url: String) {
    let _ = app.emit("content-url-changed", &url);
}

// ── entry point ───────────────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            navigate_to,
            go_back,
            go_forward,
            read_bfl,
            notify_content_url,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let main_window = handle.get_window("main").expect("no main window");

            let init_script = r"(function(){
  var _iv=function(cmd,args){var i=window.__TAURI_INTERNALS__?.invoke;if(i)i(cmd,args);};
  var _ps=history.pushState;
  history.pushState=function(s,t,u){_ps.apply(this,arguments);_iv('notify_content_url',{url:location.href});};
  var _rs=history.replaceState;
  history.replaceState=function(s,t,u){_rs.apply(this,arguments);_iv('notify_content_url',{url:location.href});};
  window.addEventListener('popstate',function(){_iv('notify_content_url',{url:location.href});});
  window.addEventListener('hashchange',function(){_iv('notify_content_url',{url:location.href});});
})();";

            let app_load = handle.clone();
            let content_builder =
                WebviewBuilder::new("content", WebviewUrl::External("about:blank".parse()?))
                    .user_agent(
                        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
                         AppleWebKit/605.1.15 (KHTML, like Gecko) \
                         Version/18.0 Safari/605.1.15",
                    )
                    .initialization_script(init_script)
                    .on_page_load(move |_wv, payload| {
                        use tauri::webview::PageLoadEvent;
                        let url = payload.url().to_string();
                        match payload.event() {
                            PageLoadEvent::Started => {
                                eprintln!("[page_load] Started  {url}");
                                let _ = app_load.emit("content-url-changed", &url);
                            }
                            PageLoadEvent::Finished => {
                                eprintln!("[page_load] Finished {url}");
                            }
                        }
                    });

            main_window.add_child(
                content_builder,
                tauri::LogicalPosition::new(0.0, 52.0),
                tauri::LogicalSize::new(1024.0, 716.0),
            )?;

            #[cfg(target_os = "macos")]
            {
                let handle2 = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                    enable_bf_gestures(&handle2);
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}


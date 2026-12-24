/*
 * [INPUT]: CLI 私有管道或用户选择的 MOD、共用的场景快照与 Tauri 2
 * [OUTPUT]: 本机应用窗口、场景检索、只读预览、通用 Agent 提示词、当前窗口摘要与 PNG 文件
 * [POS]: 桌面边界，仅注册查看命令，场景事务由 CLI 独占
 * [PROTOCOL]: 变更时更新此头部，然后检查 AGENTS.md
 */
use crate::{layout::World, preview, project::Project, store};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    env,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, State, ipc::Response};

type Reply<T> = std::result::Result<T, String>;
const PIPE: &str = "--desktop-snapshot";
struct Session {
    window: crate::session::Window,
    initial: Mutex<Option<Vec<u8>>>,
    root: Mutex<Option<PathBuf>>,
    game: Mutex<Option<PathBuf>>,
    level: Option<f32>,
    capture: Option<PathBuf>,
}

// ---- 当前进程只传数据，子进程在主线程运行窗口，不打开浏览器或网络端口 ----
pub fn present(root: &Path, data: &Value, capture: Option<&Path>) -> Result<()> {
    let mut command = Command::new(env::current_exe()?.canonicalize()?);
    command
        .arg(PIPE)
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    if let Some(path) = capture {
        command.arg(env::current_dir()?.join(path));
    } else {
        // Agent 结束本次命令会回收其进程组。独立窗口应继续保留给作者查看。
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.stderr(Stdio::null());
    }
    let mut child = command.spawn()?;
    let mut pipe =
        std::io::BufWriter::with_capacity(256 * 1024, child.stdin.take().context("无法传递场景")?);
    serde_json::to_writer(&mut pipe, data)?;
    pipe.flush()?;
    drop(pipe);
    if capture.is_some() {
        ensure!(child.wait()?.success(), "桌面截图失败");
    }
    Ok(())
}
pub fn startup() -> Option<Result<()>> {
    let mut args = env::args_os().skip(1);
    match args.next() {
        None => Some(launch(None, None, None, None, None)),
        Some(s) if s == PIPE => Some((|| {
            let mut data = vec![];
            std::io::stdin().read_to_end(&mut data)?;
            ensure!(!data.is_empty(), "缺少场景数据");
            launch(
                Some(data),
                args.next().map(PathBuf::from),
                None,
                None,
                args.next().map(PathBuf::from),
            )
        })()),
        _ => None,
    }
}
pub fn browse(root: PathBuf, game: Option<PathBuf>, level: Option<f32>) -> Result<()> {
    let dir = root.join("module.ini").is_file().then_some(root);
    launch(None, dir, game, level, None)
}
fn get<T: Clone>(v: &Mutex<T>) -> Reply<T> {
    Ok(v.lock().map_err(|_| "窗口状态不可用")?.clone())
}
// ---- 两个入口共用提示词。场景数据仅在 Agent 调用 current 时提供。 ----
#[tauri::command]
fn agent_info() -> Reply<String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!(
        "请使用本机的 oh-my-scene 协助我处理战团场景。程序路径为 {}。\n\n{}",
        json!(exe),
        crate::prompt()
    ))
}

#[tauri::command]
fn visible_scene(state: State<'_, Session>, scene: Option<Value>) -> Reply<()> {
    if state.capture.is_some() {
        return Ok(());
    }
    let module = get(&state.root)?;
    let data = module.map(|root| {
        let mut data = scene.unwrap_or_else(|| json!({"scene":null}));
        data["module"] = json!(root);
        data
    });
    state.window.update(data).map_err(|e| e.to_string())
}

#[tauri::command]
fn initial_data(state: State<'_, Session>) -> Reply<Response> {
    let data = state.initial.lock().map_err(|_| "场景不可用")?.take();
    Ok(Response::new(data.unwrap_or_default()))
}
#[tauri::command]
fn capturing(state: State<'_, Session>) -> bool {
    state.capture.is_some()
}

#[tauri::command]
async fn library(state: State<'_, Session>, choose: bool) -> Reply<Value> {
    let root = if choose {
        rfd::AsyncFileDialog::new()
            .set_title("选择包含 module.ini 的 MOD 目录")
            .pick_folder()
            .await
            .map(|f| f.path().to_owned())
    } else {
        get(&state.root)?
    };
    let Some(root) = root else {
        return Ok(Value::Null);
    };
    let (root, result) = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        let p = Project::open(&root)?;
        let name = p.root.file_name().unwrap_or_default().to_string_lossy();
        let rows = crate::list(&p, &None);
        let obj = json!({"title":name,"scenes":rows});
        Ok((p.root, obj))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))?;
    *state.root.lock().map_err(|_| "目录状态不可用")? = Some(root);
    Ok(result)
}
#[tauri::command]
async fn base_folder(state: State<'_, Session>) -> Reply<bool> {
    let Some(dir) = rfd::AsyncFileDialog::new()
        .set_title("选择包含 CommonRes 的战团本体目录")
        .pick_folder()
        .await
    else {
        return Ok(false);
    };
    if !dir.path().join("CommonRes").is_dir() {
        return Err("本体目录中没有 CommonRes".into());
    }
    *state.game.lock().map_err(|_| "本体目录不可用")? = Some(dir.path().to_owned());
    Ok(true)
}
#[tauri::command]
async fn load_scene(state: State<'_, Session>, scene: String) -> Reply<Response> {
    let root = get(&state.root)?.ok_or("请先打开 MOD")?;
    let game = get(&state.game)?;
    let level = state.level;
    tauri::async_runtime::spawn_blocking(move || -> Result<Response> {
        let p = Project::open(&root)?;
        let s = p.load(&scene)?;
        let w = World::read(&p, &s, game.as_deref(), level, true);
        let data = preview::snapshot(&w, None, false, None)?;
        Ok(Response::new(serde_json::to_vec(&data)?))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))
}

fn save(path: &Path, image: &str, point: &Value) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            && !path.try_exists()?,
        "请选择新的 PNG 文件名"
    );
    let data = image
        .strip_prefix("data:image/png;base64,")
        .context("截图格式无效")?;
    ensure!(data.len() < 96 * 1024 * 1024, "截图过大");
    let bytes = preview::annotate(&STANDARD.decode(data)?, point)?;
    store::temp(path, &bytes)?.persist_noclobber(path)?;
    Ok(())
}
#[tauri::command]
async fn save_frame(
    state: State<'_, Session>,
    app: AppHandle,
    image: String,
    point: Value,
    error: String,
) -> Reply<bool> {
    if let Some(path) = &state.capture {
        let result = if error.is_empty() {
            save(path, &image, &point)
        } else {
            Err(anyhow::anyhow!(error))
        };
        if let Err(e) = &result {
            eprintln!("{e:#}");
        }
        app.exit(if result.is_ok() { 0 } else { 1 });
        return Ok(result.is_ok());
    }
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("PNG", &["png"])
        .set_file_name("oh-my-scene.png")
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let mut path = file.path().to_owned();
    if path.extension().is_none() {
        path.set_extension("png");
    }
    save(&path, &image, &point).map_err(|e| format!("{e:#}"))?;
    Ok(true)
}

fn launch(
    initial: Option<Vec<u8>>,
    root: Option<PathBuf>,
    game: Option<PathBuf>,
    level: Option<f32>,
    capture: Option<PathBuf>,
) -> Result<()> {
    let mut ctx = tauri::generate_context!();
    let exporting = capture.is_some();
    if exporting {
        let window = &mut ctx.config_mut().app.windows[0];
        window.visible = false;
        window.focus = false;
    }
    tauri::Builder::default()
        .manage(Session {
            window: Default::default(),
            initial: Mutex::new(initial),
            root: Mutex::new(root),
            game: Mutex::new(game),
            level,
            capture,
        })
        .on_window_event(|window, event| {
            let session = window.state::<Session>();
            match event {
                tauri::WindowEvent::Focused(true) => session.window.focus(),
                tauri::WindowEvent::Destroyed => {
                    let _ = session.window.update(None);
                }
                _ => (),
            }
        })
        .setup(move |app| {
            if exporting {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    handle.exit(1)
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initial_data,
            agent_info,
            visible_scene,
            library,
            base_folder,
            load_scene,
            capturing,
            save_frame
        ])
        .run(ctx)?;
    Ok(())
}

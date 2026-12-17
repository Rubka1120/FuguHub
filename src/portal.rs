// Portals own global shortcut policy. Keep the session alive while the daemon runs.
use crate::{lang::tr, ui::Msg};
use anyhow::{Context, Result};
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut};
use async_channel::{Receiver, Sender};
use futures_util::StreamExt;

#[derive(Clone, Debug)]
pub enum Status {
    Checking,
    Ready(String),
    Unavailable,
    Failed,
}

pub fn start(tx: Sender<Msg>) -> Sender<()> {
    let (send, recv) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(anyhow::Error::from)
            .and_then(|rt| rt.block_on(run(&tx, recv)));
        if let Err(e) = result {
            eprintln!("GlobalShortcuts: {e}");
            let _ = tx.send_blocking(Msg::Portal(Status::Unavailable));
        }
    });
    send
}
fn trigger(keys: &[Shortcut]) -> String {
    keys.iter()
        .find(|k| k.id() == "toggle")
        .map(|k| k.trigger_description().to_string())
        .unwrap_or_default()
}
async fn run(tx: &Sender<Msg>, recv: Receiver<()>) -> Result<()> {
    // Older portals do not have a registry. They can still resolve the app via its desktop file.
    let _ = ashpd::register_host_app("local.FuguHub".parse()?).await;
    let proxy = GlobalShortcuts::new().await?;
    let mut activated = proxy.receive_activated().await?;
    let mut changed = proxy.receive_shortcuts_changed().await?;
    loop {
        let session = proxy.create_session().await?;
        let path = serde_json::to_value(&session)?;
        let path = path.as_str().context("missing portal session")?;
        let existing = proxy.list_shortcuts(&session).await?.response()?;
        let mut bound = existing.shortcuts().iter().any(|k| k.id() == "toggle");
        tx.send(Msg::Portal(Status::Ready(trigger(existing.shortcuts()))))
            .await?;
        let mut closed = session.receive_closed().await?;
        loop {
            tokio::select! {
                Some(event)=activated.next()=>{
                    if event.session_handle().as_str()==path && event.shortcut_id()=="toggle" {
                        tx.send(Msg::Command("--toggle".into())).await?;
                    }
                }
                Some(event)=changed.next()=>{
                    if event.session_handle().as_str()==path {
                       tx.send(Msg::Portal(Status::Ready(trigger(event.shortcuts())))).await?;
                    }
                }
                _=closed.next()=>anyhow::bail!("portal session closed"),
                request=recv.recv()=>{
                    request?;
                    if bound{
                        if proxy.configure_shortcuts(&session,None,None).await.is_err(){
                            tx.send(Msg::Portal(Status::Failed)).await?;
                        }
                    }else{
                        let key=NewShortcut::new("toggle",tr("Открыть FuguHub","Open FuguHub")).preferred_trigger("LOGO+v");
                        let result=proxy.bind_shortcuts(&session,&[key],None).await.and_then(|r|r.response());
                        match result{
                            Ok(reply) if !reply.shortcuts().is_empty()=>{
                                bound=true;
                                tx.send(Msg::Portal(Status::Ready(trigger(reply.shortcuts())))).await?;
                            }
                            _=>break,
                        }
                    }
                }
            }
        }
        drop(closed);
        session.close().await?;
    }
}

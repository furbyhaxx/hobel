use std::collections::HashMap;
use std::sync::Once;
use std::time::Duration;

use futures_lite::StreamExt;
use zbus::{Connection, Proxy, zvariant::OwnedValue};

use crate::platform::portal::{self, DEST, PATH};

use super::{NetworkStatus, portal_status, publish};

const RPC_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        drop(portal::spawn(|| async {
            let _ = watch().await;
            publish(NetworkStatus::unknown());
        }));
    });
}

async fn watch() -> Option<()> {
    let conn = portal::timeout(RPC_TIMEOUT, Connection::session()).await?.ok()?;
    let proxy = portal::timeout(RPC_TIMEOUT, async {
        portal::register_app_id(&conn).await;
        Proxy::new(&conn, DEST, PATH, "org.freedesktop.portal.NetworkMonitor").await
    }).await?.ok()?;
    let mut changed = portal::timeout(RPC_TIMEOUT, proxy.receive_signal("changed")).await?.ok()?;
    publish(read(&proxy).await?);
    while changed.next().await.is_some() {
        publish(read(&proxy).await.unwrap_or_default());
    }
    Some(())
}

async fn read(proxy: &Proxy<'_>) -> Option<NetworkStatus> {
    let values: HashMap<String, OwnedValue> = portal::timeout(RPC_TIMEOUT, proxy.call("GetStatus", &())).await?.ok()?;
    let available = bool::try_from(values.get("available")?).ok()?;
    let metered = bool::try_from(values.get("metered")?).ok()?;
    let level = u32::try_from(values.get("connectivity")?).ok()?;
    Some(portal_status(available, metered, level))
}

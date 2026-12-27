//! Monitor the actual PPP stream, independent of the UI and HTTP session.
use crate::ppp::{
    LOCAL_MAGIC, decode_ip_from_ppp, drain_fortigate_frames, encode_ip_packet, fortigate_wrap,
};
use anyhow::{Context, Result, bail};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::mpsc,
    time::{self, Duration, Instant, MissedTickBehavior},
};

const PERIOD: Duration = Duration::from_secs(5);
const LIMIT: u8 = 3;
const STALL: Duration = Duration::from_secs(15);

#[derive(Default)]
struct Health {
    adapter_misses: u8,
    echo_misses: u8,
    id: u8,
    awaiting: bool,
    echo_supported: bool,
    no_echo: bool,
}

impl Health {
    fn tick(&mut self, adapter_ok: bool) -> Result<Option<Vec<u8>>> {
        self.adapter_misses = if adapter_ok {
            0
        } else {
            self.adapter_misses + 1
        };
        if self.adapter_misses >= LIMIT {
            bail!("VPN adapter unavailable");
        }
        if self.no_echo {
            return Ok(None);
        }
        if self.awaiting {
            self.echo_misses += 1;
            if self.echo_misses >= LIMIT {
                if self.echo_supported {
                    bail!("PPP echo timeout");
                }
                // Some gateways never answer LCP Echo. Do not turn an idle
                // connection into a reconnect loop. TCP keepalive remains on.
                self.no_echo = true;
                self.awaiting = false;
                return Ok(None);
            }
        }
        self.id = self.id.wrapping_add(1);
        self.awaiting = true;
        let mut request = vec![0xc0, 0x21, 9, self.id, 0, 8];
        request.extend_from_slice(&LOCAL_MAGIC);
        Ok(Some(request))
    }

    fn control(&mut self, frame: &[u8]) -> Result<Option<Vec<u8>>> {
        if frame.len() < 6 || !frame.starts_with(&[0xc0, 0x21]) {
            return Ok(None);
        }
        let end = 2 + usize::from(u16::from_be_bytes([frame[4], frame[5]]));
        if !(6..=frame.len()).contains(&end) {
            return Ok(None);
        }
        match frame[2] {
            5 | 6 => bail!("PPP peer terminated tunnel"),
            7 if end >= 7 && frame[6] == 9 => self.no_echo = true,
            9 if end >= 10 => {
                let mut reply = frame[..end].to_vec();
                reply[2] = 10;
                reply[6..10].copy_from_slice(&LOCAL_MAGIC);
                return Ok(Some(reply));
            }
            10 if end >= 10 && self.awaiting && frame[3] == self.id => {
                self.echo_supported = true;
                self.awaiting = false;
                self.echo_misses = 0;
            }
            _ => {}
        }
        Ok(None)
    }
}

async fn write_frame(writer: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> Result<()> {
    time::timeout(STALL, async {
        writer.write_all(bytes).await?;
        writer.flush().await
    })
    .await
    .context("Tunnel write stalled")?
    .context("write packet to tunnel")
}

// Cancelling this future closes both halves and both adapter queues. No
// detached I/O task may keep the previous connection alive during recovery.
pub async fn pump(
    mut reader: impl AsyncRead + Unpin,
    mut writer: impl AsyncWrite + Unpin,
    mut outbound: mpsc::Receiver<Vec<u8>>,
    inbound: mpsc::Sender<Vec<u8>>,
    mut adapter_ok: impl FnMut() -> bool,
) -> Result<()> {
    let mut health = Health::default();
    let mut ticks = time::interval_at(Instant::now() + PERIOD, PERIOD);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut buf = vec![0u8; 65536];
    let mut stream = Vec::with_capacity(8192);
    loop {
        tokio::select! {
            _ = ticks.tick() => {
                if let Some(echo) = health.tick(adapter_ok() && !inbound.is_closed())? {
                    write_frame(&mut writer, &fortigate_wrap(&echo)).await?;
                }
                // Only the local watchdog consumes this fixed progress marker.
                println!("TUNNELMEND_TICK");
                std::io::Write::flush(&mut std::io::stdout())?;
            }
            packet = outbound.recv() => {
                let packet = packet.context("VPN adapter unavailable")?;
                write_frame(&mut writer, &encode_ip_packet(&packet)).await?;
            }
            n = reader.read(&mut buf) => {
                let n = n.context("read from tunnel")?;
                if n == 0 { bail!("tunnel closed"); }
                stream.extend_from_slice(&buf[..n]);
                for frame in drain_fortigate_frames(&mut stream) {
                    if let Some(ip) = decode_ip_from_ppp(&frame) {
                        // Real inbound data also proves the peer is alive.
                        health.echo_misses = 0;
                        time::timeout(STALL, inbound.send(ip)).await.context("VPN adapter stalled")?
                            .map_err(|_|anyhow::anyhow!("VPN adapter unavailable"))?;
                    } else if let Some(reply) = health.control(&frame)? {
                        write_frame(&mut writer,&fortigate_wrap(&reply)).await?;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{duplex, split};

    #[test]
    fn only_consecutive_adapter_failures_count() {
        let mut h = Health::default();
        for up in [false, false, true, false, false] {
            h.tick(up).unwrap();
        }
        assert_eq!(
            h.tick(false).unwrap_err().to_string(),
            "VPN adapter unavailable"
        );
    }

    #[test]
    fn no_reply_support_is_not_a_failure() {
        let mut h = Health::default();
        for _ in 0..3 {
            assert!(h.tick(true).unwrap().is_some());
        }
        for _ in 0..100 {
            assert!(h.tick(true).unwrap().is_none());
        }
        assert!(h.control(&[0xc0, 0x21, 5, 3, 0, 4]).is_err());
    }

    #[test]
    fn peer_echo_is_answered_and_malformed_replies_do_not_reset_misses() {
        let mut h = Health::default();
        let req = [0xc0, 0x21, 9, 99, 0, 10, 1, 2, 3, 4, 8, 9];
        let reply = h.control(&req).unwrap().unwrap();
        assert_eq!(&reply[..6], &[0xc0, 0x21, 10, 99, 0, 10]);
        assert_eq!(&reply[6..10], &LOCAL_MAGIC);
        assert_eq!(&reply[10..], &[8, 9]);
        let mut response = h.tick(true).unwrap().unwrap();
        response[2] = 10;
        h.control(&response).unwrap();
        for _ in 0..3 {
            h.tick(true).unwrap();
            h.control(&response).unwrap(); // old identifier
            h.control(&[0xc0, 0x21, 10, h.id, 0, 8]).unwrap(); // truncated
        }
        assert!(h.tick(true).is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn live_socket_without_echo_is_closed_after_three_misses() {
        let (client, mut peer) = duplex(1024);
        let (r, w) = split(client);
        let (_tx, rx) = mpsc::channel(2);
        let (tx, _rx) = mpsc::channel(2);
        let task = tokio::spawn(pump(r, w, rx, tx, || true));
        let mut buf = [0; 16];
        for n in 1..=7 {
            peer.read_exact(&mut buf).await.unwrap();
            assert_eq!(&buf[6..10], &[0xc0, 0x21, 9, n]);
            if n == 1 || n == 4 {
                // Two missed echoes followed by a valid reply must recover.
                buf[8] = 10;
                buf[12..].copy_from_slice(&[5, 6, 7, 8]);
                peer.write_all(&buf).await.unwrap();
            }
        }
        assert!(!task.is_finished());
        let err = time::timeout(PERIOD + Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err();
        assert_eq!(err.to_string(), "PPP echo timeout");
        assert_eq!(peer.read(&mut buf).await.unwrap(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn ip_packets_continue_while_idle_checks_are_running() {
        let (client, mut peer) = duplex(1024);
        let (r, w) = split(client);
        let (out_tx, rx) = mpsc::channel(2);
        let (tx, mut in_rx) = mpsc::channel(2);
        let task = tokio::spawn(pump(r, w, rx, tx, || true));
        let mut buf = [0; 16];
        for _ in 0..3 {
            peer.read_exact(&mut buf).await.unwrap();
        }
        time::sleep(Duration::from_secs(60)).await;
        let packet = vec![0x45, 0, 0, 20, 11, 22, 33, 44];
        out_tx.send(packet.clone()).await.unwrap();
        peer.read_exact(&mut buf).await.unwrap();
        assert_eq!(buf.as_slice(), encode_ip_packet(&packet));
        peer.write_all(&buf).await.unwrap();
        assert_eq!(in_rx.recv().await.unwrap(), packet);
        drop(peer);
        assert_eq!(
            task.await.unwrap().unwrap_err().to_string(),
            "tunnel closed"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn blocked_writes_cannot_freeze_the_engine() {
        let (client, _peer) = duplex(1);
        let (r, w) = split(client);
        let (out_tx, rx) = mpsc::channel(2);
        let (tx, _rx) = mpsc::channel(2);
        out_tx.send(vec![0; 64]).await.unwrap();
        assert_eq!(
            pump(r, w, rx, tx, || true).await.unwrap_err().to_string(),
            "Tunnel write stalled"
        );
    }
}

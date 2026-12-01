use crate::input::pointer_pool::TouchPacket;
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

const PKT_TOUCH: u8 = 0x01;
#[allow(dead_code)]
const PKT_KEY: u8 = 0x02;
const PKT_POWER: u8 = 0x03;

/// Non-blocking binary control packet client.
/// Uses a dedicated writer thread so Win32 UI input hooks never stall on TCP writes.
#[derive(Clone)]
pub struct ControlClient {
    tx: Arc<Mutex<Option<Sender<Vec<u8>>>>>,
    swipe_tx: Arc<Mutex<Option<Sender<Vec<TouchPacket>>>>>,
}

impl ControlClient {
    pub fn new() -> Self {
        Self {
            tx: Arc::new(Mutex::new(None)),
            swipe_tx: Arc::new(Mutex::new(None)),
        }
    }

    pub fn connect(&self, addr: &str) -> Result<(), String> {
        let mut s = TcpStream::connect(addr).map_err(|e| format!("Control connect failed: {e}"))?;
        let _ = s.set_nodelay(true);

        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        if let Ok(mut guard) = self.tx.lock() {
            *guard = Some(tx);
        }

        let (stx, srx) = mpsc::channel::<Vec<TouchPacket>>();
        if let Ok(mut guard) = self.swipe_tx.lock() {
            *guard = Some(stx);
        }

        let client_for_swipe = self.clone();
        std::thread::spawn(move || {
            while let Ok(pkts) = srx.recv() {
                let total = pkts.len();
                for (i, pkt) in pkts.into_iter().enumerate() {
                    if i + 1 == total && total > 2 {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                    }
                    client_for_swipe.send_touch(pkt);
                    if i + 1 < total {
                        std::thread::sleep(std::time::Duration::from_millis(8));
                    }
                }
            }
        });

        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut batch = first;
                while let Ok(more) = rx.try_recv() {
                    batch.extend_from_slice(&more);
                    if batch.len() >= 4096 {
                        break;
                    }
                }
                if s.write_all(&batch).is_err() {
                    break;
                }
            }
        });

        Ok(())
    }

    pub fn disconnect(&self) {
        if let Ok(mut guard) = self.tx.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.swipe_tx.lock() {
            *guard = None;
        }
    }

    pub fn send_touch(&self, pkt: TouchPacket) {
        let mut buf = [0u8; 11];
        buf[0] = PKT_TOUCH;
        buf[1] = pkt.action as u8;
        buf[2] = pkt.pointer_id;
        buf[3..7].copy_from_slice(&pkt.x.to_be_bytes());
        buf[7..11].copy_from_slice(&pkt.y.to_be_bytes());
        self.enqueue(buf.to_vec());
    }

    pub fn send_touch_batch(&self, pkts: &[TouchPacket]) {
        if pkts.is_empty() {
            return;
        }
        let mut batch = Vec::with_capacity(pkts.len() * 11);
        for &pkt in pkts {
            batch.push(PKT_TOUCH);
            batch.push(pkt.action as u8);
            batch.push(pkt.pointer_id);
            batch.extend_from_slice(&pkt.x.to_be_bytes());
            batch.extend_from_slice(&pkt.y.to_be_bytes());
        }
        self.enqueue(batch);
    }

    pub fn send_swipe_sequence(&self, pkts: Vec<TouchPacket>) {
        if pkts.is_empty() {
            return;
        }
        if let Ok(guard) = self.swipe_tx.lock() {
            if let Some(stx) = guard.as_ref() {
                let _ = stx.send(pkts);
            }
        }
    }

    #[allow(dead_code)]
    pub fn send_key(&self, android_keycode: i32, down: bool) {
        let mut buf = [0u8; 6];
        buf[0] = PKT_KEY;
        buf[1..5].copy_from_slice(&android_keycode.to_be_bytes());
        buf[5] = if down { 0 } else { 1 };
        self.enqueue(buf.to_vec());
    }

    pub fn send_screen_power(&self, on: bool) {
        self.enqueue(vec![PKT_POWER, if on { 1 } else { 0 }]);
    }

    fn enqueue(&self, data: Vec<u8>) {
        if let Ok(guard) = self.tx.lock() {
            if let Some(tx) = guard.as_ref() {
                let _ = tx.send(data);
            }
        }
    }
}

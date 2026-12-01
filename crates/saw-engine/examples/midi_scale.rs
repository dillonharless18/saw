use std::thread::sleep;
use std::time::Duration;

use midir::MidiOutput;
use midir::os::unix::VirtualOutput;

const PORT_NAME: &str = "SAW scale";
const NOTE_ON: u8 = 0x90;
const NOTE_OFF: u8 = 0x80;
const VELOCITY: u8 = 100;
const C_MAJOR_UP_FROM_MIDDLE_C: [u8; 8] = [60, 62, 64, 65, 67, 69, 71, 72];
const NOTE_HELD: Duration = Duration::from_millis(250);
const BETWEEN_NOTES: Duration = Duration::from_millis(50);
const BETWEEN_SCALES: Duration = Duration::from_secs(1);

fn up_and_down() -> impl Iterator<Item = u8> {
    C_MAJOR_UP_FROM_MIDDLE_C.into_iter().chain(C_MAJOR_UP_FROM_MIDDLE_C.into_iter().rev().skip(1))
}

fn main() -> Result<(), String> {
    let output = MidiOutput::new("SAW scale sender").map_err(|e| e.to_string())?;
    let mut port = output.create_virtual(PORT_NAME).map_err(|e| e.to_string())?;
    println!("sending a C major scale on the virtual MIDI input \"{PORT_NAME}\" until Ctrl-C");
    println!("start the app after this: it opens the MIDI inputs present at launch");
    loop {
        for pitch in up_and_down() {
            port.send(&[NOTE_ON, pitch, VELOCITY]).map_err(|e| e.to_string())?;
            sleep(NOTE_HELD);
            port.send(&[NOTE_OFF, pitch, 0]).map_err(|e| e.to_string())?;
            sleep(BETWEEN_NOTES);
        }
        sleep(BETWEEN_SCALES);
    }
}

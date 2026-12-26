use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::Command,
    thread,
    time::Duration,
};

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args[1] == "--descendant" {
        thread::sleep(Duration::from_secs(60));
        return;
    }
    assert_eq!(args[1], "--flash-cli");
    let rom = Path::new(&args[2]);
    assert_eq!(Path::new(&args[3]), rom.join("scatter.txt"));
    assert_eq!(args[4], "MT6582");
    let scenario = fs::read_to_string(rom.join("scenario")).unwrap();
    match scenario.as_str() {
        "wait" | "result-with-child" => {
            let child = Command::new(&args[0]).arg("--descendant").spawn().unwrap();
            fs::write(rom.join("child"), child.id().to_string()).unwrap();
            if scenario == "result-with-child" {
                println!("[RESULT] 1 FLASH_OK");
                return;
            }
            print!("[STEP] PLEASE_WAIT\r\n");
            io::stdout().flush().unwrap();
            thread::sleep(Duration::from_secs(60));
        }
        "write" => {
            eprintln!("[STEP] DETECT");
            thread::sleep(Duration::from_secs(2));
            println!("[RESULT] 1 FLASH_OK");
        }
        "queued-detection" => {
            println!("[STEP] PLEASE_WAIT\n[STEP] DETECT");
            thread::sleep(Duration::from_secs(2));
            println!("[RESULT] 1 FLASH_OK");
        }
        "missing-result" => {}
        "failure" => println!("[RESULT] 0 USB_DRIVER_MISSING"),
        _ => panic!("unexpected test scenario"),
    }
}

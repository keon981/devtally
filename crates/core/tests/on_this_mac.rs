//! Checks against the real macOS tools. They touch the machine they run on (each cleans up only
//! what it made itself), so they run on request: `cargo test --test on_this_mac -- --ignored`.
#![cfg(target_os = "macos")]

use std::{fs, path::Path, process::Command, sync::Mutex, sync::atomic::AtomicBool, time::Duration};

use devtally_core::{
    clean::{Action, CleanEvent, Item, Places, clean, move_to_trash, scan},
    config::Config,
    network,
    status::Monitor,
};

fn simctl(args: &[&str]) -> String {
    let out = Command::new("xcrun").arg("simctl").args(args).output().unwrap();
    assert!(out.status.success(), "simctl {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn everything(places: &Places) -> Vec<Item> {
    let items = Mutex::new(Vec::new());
    scan(places, &Config::default(), &AtomicBool::new(false), |event| {
        if let CleanEvent::Item(item) = event {
            items.lock().unwrap().push(*item);
        }
    });
    items.into_inner().unwrap()
}

#[test]
#[ignore = "uses the real Trash"]
fn folders_go_to_the_trash() {
    let home = Places::system().unwrap().home;
    let name = format!("devtally-test-{}", std::process::id());
    let folder = home.join(&name);
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("note.txt"), "still here").unwrap();
    move_to_trash(&folder).unwrap();
    assert!(!folder.exists());
    let trashed = home.join(".Trash").join(&name);
    assert_eq!(fs::read_to_string(trashed.join("note.txt")).unwrap(), "still here");
    fs::remove_dir_all(trashed).unwrap();
}

#[test]
#[ignore = "creates and deletes a simulator"]
fn simulators_are_listed_and_deleted() {
    let types = simctl(&["list", "devicetypes"]);
    let phones = types
        .lines()
        .filter_map(|l| l.rsplit_once('(').map(|(_, id)| id.trim_end_matches(')')))
        .filter(|id| id.contains("iPhone"))
        .collect::<Vec<_>>();
    // Old models have no installed system version to go with them, so try until one works.
    let udid = phones
        .iter()
        .find_map(|phone| {
            let out = Command::new("xcrun").args(["simctl", "create", "DevTally Test", phone]).output();
            let out = out.unwrap();
            out.status.success().then(|| String::from_utf8(out.stdout).unwrap().trim().to_owned())
        })
        .expect("a simulator can be created");
    let places = Places::system().unwrap();

    let items = everything(&places);
    for item in &items {
        println!("{:>14} {:?} {} | {:?}", item.bytes, item.cost, item.title, item.blocked);
    }
    let ours = items.iter().find(|i| i.path.ends_with(&udid)).expect("the new simulator is listed");
    assert!(ours.title.contains("DevTally Test") && matches!(ours.action, Action::Run(_)));
    clean(ours, &places, &Config::default(), |_: &Path| panic!("must not go to the Trash")).unwrap();
    assert!(!simctl(&["list", "devices"]).contains(&udid));
}

#[test]
#[ignore = "prints this machine's figures"]
fn figures_of_this_machine() {
    let mut monitor = Monitor::new().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    println!("{:#?}\n{:#?}", monitor.machine(), monitor.sample());
    println!("{:?} proxy {:?}", network::local_addresses(), network::system_proxy());
    assert!(!network::local_addresses().is_empty());
    println!("public {:?}", network::public_ip(None).unwrap());
}

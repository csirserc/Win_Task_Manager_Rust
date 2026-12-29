fn main() {
    let t = std::time::Instant::now();
    match tm_platform::services::list_services() {
        Ok(list) => {
            println!("services: {} in {:?}", list.len(), t.elapsed());
            for s in list.iter().take(8) {
                println!(
                    "  {:28} {:?} {:?} pid={:?} stop={} desc={:?}",
                    s.name,
                    s.state,
                    s.start_type,
                    s.pid,
                    s.can_stop,
                    s.description.chars().take(50).collect::<String>()
                );
            }
            let running = list.iter().filter(|s| s.state == tm_core::ServiceState::Running).count();
            println!("running: {running}");
        }
        Err(e) => println!("services error: {e}"),
    }
    let t = std::time::Instant::now();
    let startup = tm_platform::startup::list_startup();
    println!("startup: {} in {:?}", startup.len(), t.elapsed());
    for s in &startup {
        println!(
            "  [{}] {:32} scope={:32} admin={} cmd={:?}",
            if s.enabled { "on " } else { "off" },
            s.name,
            s.scope,
            s.requires_admin,
            s.command.chars().take(70).collect::<String>()
        );
    }
}

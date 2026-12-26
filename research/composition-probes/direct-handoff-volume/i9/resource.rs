// Common to all six benchmark child binaries. Snapshot outside the API
// marks. All identifiers and providers here are for the research example.
#[derive(Clone, Copy)]
struct ResourceObservation {
    cpu_us: i64,
    switches: (i64, i64),
    fields: [i64; 4],
}

fn process_fields() -> [i64; 4] {
    // Linux proc(5) fields 10, 12, 14 and 15. The comm in () can contain spaces.
    let line = std::fs::read_to_string("/proc/self/stat").unwrap();
    let tail = line.rsplit_once(')').unwrap().1;
    let mut fields = tail.split_ascii_whitespace();
    let mut field = |skip| fields.nth(skip).unwrap().parse::<i64>().unwrap();
    [field(7), field(1), field(1), field(0)]
}

fn cpu_us() -> i64 {
    (rusage(0).0 * 1_000_000.0).round() as i64
}

static RESOURCE_OBSERVATIONS: std::sync::Mutex<Option<(ResourceObservation, ResourceObservation)>> =
    std::sync::Mutex::new(None);

fn observe_before() -> ResourceObservation {
    ResourceObservation {
        fields: process_fields(),
        switches: ctx_switches(),
        cpu_us: cpu_us(),
    }
}

fn observe_after(pre: ResourceObservation) {
    let post = ResourceObservation {
        cpu_us: cpu_us(),
        switches: ctx_switches(),
        fields: process_fields(),
    };
    let mut row = RESOURCE_OBSERVATIONS.lock().unwrap();
    assert!(row.replace((pre, post)).is_none());
}

fn handoff_receipt() -> String {
    let code = std::env::var("HANDOFF_BINARY").expect("use the registered launcher");
    let (a, b) = RESOURCE_OBSERVATIONS.lock().unwrap().take().unwrap();
    let delta: [i64; 4] = std::array::from_fn(|i| b.fields[i] - a.fields[i]);
    format!(
        ",\"handoff_binary\":{code},\"call_resource\":{{\"cpu_us\":{},\"voluntary\":{},\"preempted\":{},\"minor\":{},\"major\":{},\"user_ticks\":{},\"system_ticks\":{}}}",
        b.cpu_us - a.cpu_us,
        b.switches.0 - a.switches.0,
        b.switches.1 - a.switches.1,
        delta[0],
        delta[1],
        delta[2],
        delta[3]
    )
}

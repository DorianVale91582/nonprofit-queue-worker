mod queue_worker;

use queue_worker::{InfraiQueue, JobKind, NonprofitJob};

fn main() {
    let queue_name = "nonprofit-jobs";
    let job = NonprofitJob { id: "receipt-17".into(), kind: JobKind::DonorReceipt, recipient: "donor@example.org".into() };
    println!("prepared {} for {}", job.id, job.recipient);
    if std::env::args().any(|arg| arg == "--demo") {
        println!("demo decision: process=true when active_workers=3 and limit=4");
        return;
    }
    let client = match InfraiQueue::from_env() {
        Ok(client) => client,
        Err(error) => { eprintln!("configuration error: {:?}", error); return; }
    };
    match client.create_queue(queue_name) {
        Ok(_) => println!("queue ready: {}", queue_name),
        Err(error) => eprintln!("queue request rejected: {:?}", error),
    }
}

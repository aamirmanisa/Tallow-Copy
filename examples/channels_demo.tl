// Tallow PQC-Encrypted Channels Demo (v0.2)
// Typed channels with post-quantum encryption
//
// Run: tallow run examples/channels_demo.tl

@agent_task(
    id:           task_id,
    timeout:      30.seconds,
    max_requests: 10,
    can_write:    false,
    can_store:    false,
    can_spawn:    true,
    memory_limit: 128.mb
)
@legal(basis: .research, purpose: "demonstrate agent communication")
fn producer(ch: Chan<String>) -> String {
    ch.send("hello from producer")
    ch.send("data packet 1")
    ch.send("data packet 2")
    "producer done"
}

@agent_task(
    id:           task_id,
    timeout:      30.seconds,
    max_requests: 10,
    can_write:    false,
    can_store:    false,
    can_spawn:    false,
    memory_limit: 128.mb
)
@legal(basis: .research, purpose: "demonstrate agent communication")
fn consumer(ch: Chan<String>) -> String {
    let msg1 = ch.recv()
    let msg2 = ch.recv()
    let msg3 = ch.recv()
    "received: {msg1}, {msg2}, {msg3}"
}

fn main() {
    print("=== Tallow PQC-Encrypted Channels ===")
    print("")

    // Create a typed channel (PQC-encrypted automatically)
    let ch = Chan<String>.new(8)
    print("Channel created (buffer: 8, encrypted: ML-KEM)")
    print("Closed: {ch.is_closed()}")

    // Send and receive
    ch.send("message 1")
    ch.send("message 2")
    print("Sent 2 messages")

    let msg = ch.recv()
    print("Received: {msg}")

    let msg2 = ch.recv()
    print("Received: {msg2}")

    // Close channel
    ch.close()
    print("Channel closed: {ch.is_closed()}")

    print("")
    print("All messages encrypted with post-quantum cryptography!")
}

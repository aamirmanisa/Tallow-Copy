// tallow.ws — WebSocket client for real-time data feeds.
//
// Connects to ws:// servers and receives streaming text frames.

struct WebSocket {
    url: String,
}

// Connect to a WebSocket server (ws:// only, wss:// not yet supported)
fn WS.connect(url: String) -> WebSocket

// Receive next message with timeout (ms). Returns nil on timeout.
fn WebSocket.recv(self, timeout_ms: Int?) -> String?

// Receive all available messages up to a limit. Blocks up to 5s.
fn WebSocket.recv_all(self, limit: Int?) -> [String]

// Send a text message
fn WebSocket.send(self, text: String)

// Close the connection
fn WebSocket.close(self)

package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/gorilla/websocket"
)

func newTestIPCHub(t *testing.T) (*IPCHub, *httptest.Server, *websocket.Conn) {
	t.Helper()
	hub := NewIPCHub()
	hub.pingInterval = 20 * time.Millisecond
	hub.pongWait = 250 * time.Millisecond
	hub.writeWait = 100 * time.Millisecond
	server := httptest.NewServer(http.HandlerFunc(hub.HandleWebSocket))
	t.Cleanup(server.Close)

	conn, _, err := websocket.DefaultDialer.Dial("ws"+server.URL[len("http"):], nil)
	if err != nil {
		t.Fatalf("dial websocket: %v", err)
	}
	t.Cleanup(func() { _ = conn.Close() })
	return hub, server, conn
}

func TestWebSocketHeartbeatKeepsIdleClientAlive(t *testing.T) {
	hub, _, conn := newTestIPCHub(t)
	var pings atomic.Int32
	conn.SetPingHandler(func(data string) error {
		pings.Add(1)
		return conn.WriteControl(websocket.PongMessage, []byte(data), time.Now().Add(time.Second))
	})
	deadline := time.Now().Add(400 * time.Millisecond)
	for pings.Load() < 3 && time.Now().Before(deadline) {
		_ = conn.SetReadDeadline(time.Now().Add(100 * time.Millisecond))
		_, _, err := conn.ReadMessage()
		if err != nil {
			if ne, ok := err.(interface{ Timeout() bool }); ok && ne.Timeout() {
				continue
			}
			t.Fatalf("idle connection closed unexpectedly: %v", err)
		}
	}
	if pings.Load() < 3 {
		t.Fatalf("expected at least 3 heartbeat pings, got %d", pings.Load())
	}
	if got := hub.ClientCount(); got != 1 {
		t.Fatalf("expected one connected client, got %d", got)
	}
}

func TestWebSocketPongAndConcurrentBroadcastWrites(t *testing.T) {
	hub, _, conn := newTestIPCHub(t)
	var readErr atomic.Value
	var reader sync.WaitGroup
	reader.Add(1)
	go func() {
		defer reader.Done()
		for {
			_, data, err := conn.ReadMessage()
			if err != nil {
				readErr.Store(err)
				return
			}
			var msg OutboundMessage
			if json.Unmarshal(data, &msg) == nil && msg.Type == "PONG" {
				return
			}
		}
	}()

	if err := conn.WriteJSON(InboundCommand{Type: "PING"}); err != nil {
		t.Fatalf("send application ping: %v", err)
	}
	var writers sync.WaitGroup
	for i := 0; i < 12; i++ {
		writers.Add(1)
		go func() {
			defer writers.Done()
			for j := 0; j < 10; j++ {
				hub.Broadcast(OutboundMessage{Type: "TEST", Timestamp: time.Now().UnixMilli()})
			}
		}()
	}
	writers.Wait()
	reader.Wait()
	if err := readErr.Load(); err != nil {
		t.Fatalf("websocket read failed: %v", err)
	}
	if got := hub.ClientCount(); got != 1 {
		t.Fatalf("expected client to remain connected, got %d", got)
	}
func TestWebSocketRateLimitClosesFloodingClient(t *testing.T) {
	_, _, conn := newTestIPCHub(t)
	for i := 0; i < 121; i++ {
		if err := conn.WriteJSON(InboundCommand{Type: "PING"}); err != nil {
			break
		}
	}
	_ = conn.SetReadDeadline(time.Now().Add(2 * time.Second))
	for {
		_, _, err := conn.ReadMessage()
		if err == nil {
			continue
		}
		closeErr, ok := err.(*websocket.CloseError)
		if !ok || closeErr.Code != websocket.ClosePolicyViolation {
			t.Fatalf("expected rate-limit policy close, got %v", err)
		}
		return
	}
}

}

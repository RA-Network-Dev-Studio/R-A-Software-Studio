package main

import (
	"encoding/json"
	"log"
	"net"
	"net/http"
	"strings"
	"sync"
	"time"

	"github.com/gorilla/websocket"
)

type InboundCommand struct {
	Type       string `json:"type"`
	Path       string `json:"path,omitempty"`
	IntervalMs int    `json:"intervalMs,omitempty"`
}

type OutboundMessage struct {
	Type      string      `json:"type"`
	Timestamp int64       `json:"timestamp"`
	Payload   interface{} `json:"payload"`
}

type ipcClient struct {
	conn    *websocket.Conn
	writeMu sync.Mutex
}

type IPCHub struct {
	mu           sync.RWMutex
	clients      map[*websocket.Conn]*ipcClient
	handler      func(InboundCommand)
	upgrader     websocket.Upgrader
	pingInterval time.Duration
	pongWait     time.Duration
	writeWait    time.Duration
}

func NewIPCHub() *IPCHub {
	return &IPCHub{
		clients:      make(map[*websocket.Conn]*ipcClient),
		pingInterval: 25 * time.Second,
		pongWait:     60 * time.Second,
		writeWait:    2 * time.Second,
		upgrader: websocket.Upgrader{
			ReadBufferSize:  4096,
			WriteBufferSize: 8192,
			CheckOrigin: func(r *http.Request) bool {
				// The Go sidecar is a local IPC service, never a general browser API.
				origin := strings.ToLower(strings.TrimSpace(r.Header.Get("Origin")))
				return origin == "" ||
					origin == "null" ||
					origin == "file://" ||
					origin == "http://127.0.0.1:5173" ||
					origin == "http://localhost:5173"
			},
		},
	}
}

func (h *IPCHub) SetCommandHandler(fn func(InboundCommand)) {
	h.mu.Lock()
	h.handler = fn
	h.mu.Unlock()
}

func (h *IPCHub) ClientCount() int {
	h.mu.RLock()
	defer h.mu.RUnlock()
	return len(h.clients)
}

func (h *IPCHub) HandleWebSocket(w http.ResponseWriter, r *http.Request) {
	host, _, splitErr := net.SplitHostPort(r.RemoteAddr)
	remoteIP := net.ParseIP(strings.Trim(host, "[]"))
	if splitErr != nil || remoteIP == nil || !remoteIP.IsLoopback() {
		http.Error(w, "loopback IPC only", http.StatusForbidden)
		return
	}
	conn, err := h.upgrader.Upgrade(w, r, nil)
	if err != nil {
		log.Printf("[ra-core] WS upgrade failed: %v", err)
		return
	}

	client := &ipcClient{conn: conn}
	conn.SetReadLimit(64 * 1024)
	_ = conn.SetReadDeadline(time.Now().Add(h.pongWait))
	conn.SetPongHandler(func(string) error {
		return conn.SetReadDeadline(time.Now().Add(h.pongWait))
	})

	h.mu.Lock()
	h.clients[conn] = client
	h.mu.Unlock()

	stopPings := make(chan struct{})
	defer func() {
		close(stopPings)
		h.mu.Lock()
		delete(h.clients, conn)
		h.mu.Unlock()
		_ = conn.Close()
	}()

	// Keep idle Electron clients alive. All data/control writes are serialized
	// because Gorilla WebSocket permits one concurrent writer per connection.
	go func() {
		ticker := time.NewTicker(h.pingInterval)
		defer ticker.Stop()
		for {
			select {
			case <-stopPings:
				return
			case <-ticker.C:
				client.writeMu.Lock()
				_ = conn.SetWriteDeadline(time.Now().Add(h.writeWait))
				err := conn.WriteMessage(websocket.PingMessage, nil)
				client.writeMu.Unlock()
				if err != nil {
					_ = conn.Close()
					return
				}
			}
		}
	}()

	windowStarted := time.Now()
	messageCount := 0
	byteCount := 0
	for {
		_, data, err := conn.ReadMessage()
		if err != nil {
			return
		}
		now := time.Now()
		if now.Sub(windowStarted) >= time.Second {
			windowStarted = now
			messageCount = 0
			byteCount = 0
		}
		messageCount++
		byteCount += len(data)
		if messageCount > 120 || byteCount > 4*1024*1024 {
			client.writeMu.Lock()
			_ = conn.WriteControl(websocket.CloseMessage,
				websocket.FormatCloseMessage(websocket.ClosePolicyViolation, "IPC rate limit exceeded"),
				time.Now().Add(h.writeWait))
			client.writeMu.Unlock()
			return
		}
		var cmd InboundCommand
		if err := json.Unmarshal(data, &cmd); err != nil {
			continue
		}
		if cmd.Type == "PING" {
			client.writeMu.Lock()
			_ = conn.SetWriteDeadline(time.Now().Add(h.writeWait))
			_ = conn.WriteJSON(OutboundMessage{
				Type:      "PONG",
				Timestamp: time.Now().UnixMilli(),
			})
			client.writeMu.Unlock()
			continue
		}
		h.mu.RLock()
		fn := h.handler
		h.mu.RUnlock()
		if fn != nil {
			fn(cmd)
		}
	}
}

func (h *IPCHub) Broadcast(msg OutboundMessage) {
	raw, err := json.Marshal(msg)
	if err != nil {
		return
	}

	h.mu.RLock()
	clients := make([]*ipcClient, 0, len(h.clients))
	for _, client := range h.clients {
		clients = append(clients, client)
	}
	h.mu.RUnlock()

	for _, client := range clients {
		client.writeMu.Lock()
		_ = client.conn.SetWriteDeadline(time.Now().Add(h.writeWait))
		err := client.conn.WriteMessage(websocket.TextMessage, raw)
		client.writeMu.Unlock()
		if err != nil {
			h.mu.Lock()
			delete(h.clients, client.conn)
			h.mu.Unlock()
			_ = client.conn.Close()
		}
	}
}

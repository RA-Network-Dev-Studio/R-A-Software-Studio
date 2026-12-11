package main

import (
	"encoding/json"
	"log"
	"net/http"
	"strings"
	"sync/atomic"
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

type IPCHub struct {
	mu       sync.RWMutex
	clients  map[*websocket.Conn]struct{}
	handler  func(InboundCommand)
	upgrader websocket.Upgrader
}

func NewIPCHub() *IPCHub {
	return &IPCHub{
		clients: make(map[*websocket.Conn]*ipcClient),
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
	conn, err := h.upgrader.Upgrade(w, r, nil)
	if err != nil {
		log.Printf("[ra-core] WS upgrade failed: %v", err)
		return
	}

	conn.SetReadLimit(64 * 1024)
	_ = conn.SetReadDeadline(time.Now().Add(60 * time.Second))
	conn.SetPongHandler(func(string) error {
		return conn.SetReadDeadline(time.Now().Add(60 * time.Second))
	})

	h.mu.Lock()
	h.clients[conn] = struct{}{}
	h.mu.Unlock()

	defer func() {
		h.mu.Lock()
		delete(h.clients, conn)
		h.mu.Unlock()
		_ = conn.Close()
	}()

	for {
		_, data, err := conn.ReadMessage()
		if err != nil {
			return
		}
		var cmd InboundCommand
		if err := json.Unmarshal(data, &cmd); err != nil {
			continue
		}
		if cmd.Type == "PING" {
			_ = conn.WriteJSON(OutboundMessage{
				Type:      "PONG",
				Timestamp: time.Now().UnixMilli(),
			})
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
	conns := make([]*websocket.Conn, 0, len(h.clients))
	for c := range h.clients {
		conns = append(conns, c)
	}
	h.mu.RUnlock()

	for _, c := range conns {
		_ = c.SetWriteDeadline(time.Now().Add(2 * time.Second))
		if err := c.WriteMessage(websocket.TextMessage, raw); err != nil {
			h.mu.Lock()
			delete(h.clients, c)
			h.mu.Unlock()
			_ = c.Close()
		}
	}
}

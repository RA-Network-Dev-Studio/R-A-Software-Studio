package main

import (
	"context"
	"encoding/json"
	"log"
	"net"
	"net/http"
	"os"
	"os/signal"
	"runtime"
	"syscall"
	"time"
)

const (
	coreVersion     = "1.0.0-alpha.1"
	defaultCoreAddr = "127.0.0.1:8766"
)

type HealthPayload struct {
	Service        string  `json:"service"`
	Version        string  `json:"version"`
	UptimeSeconds  int64   `json:"uptimeSeconds"`
	MemoryAllocMB  float64 `json:"memoryAllocMB"`
	MemorySysMB    float64 `json:"memorySysMB"`
	Goroutines     int     `json:"goroutines"`
	WatchedFolder  string  `json:"watchedFolder"`
	TailscaleReady bool    `json:"tailscaleReady"`
	PeerCount      int     `json:"peerCount"`
	ConnectedClients int   `json:"connectedClients"`
}

func main() {
	addr := os.Getenv("RA_CORE_ADDR")
	if addr == "" {
		if port := os.Getenv("RA_CORE_PORT"); port != "" {
			addr = "127.0.0.1:" + port
		} else {
			addr = defaultCoreAddr
		}
	}

	// The Go core is an IPC sidecar. Refuse non-loopback bind addresses even
	// when an inherited environment variable attempts to expose it to a network.
	host, _, splitErr := net.SplitHostPort(addr)
	if splitErr != nil || net.ParseIP(host) == nil || !net.ParseIP(host).IsLoopback() {
		log.Fatalf("[ra-core] Refusing non-loopback listen address: %q", addr)
	}

	startedAt := time.Now()
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()

	hub := NewIPCHub()
	watcher := NewFolderWatcher(func(evt FileChangeEvent) {
		hub.Broadcast(OutboundMessage{
			Type:      "FILE_EVENT",
			Timestamp: time.Now().UnixMilli(),
			Payload:   evt,
		})
	})
	defer watcher.Close()

	tsMonitor := NewTailscaleMonitor(4*time.Second, func(state TailscaleSnapshot) {
		hub.Broadcast(OutboundMessage{
			Type:      "TAILSCALE_STATE",
			Timestamp: time.Now().UnixMilli(),
			Payload:   state,
		})
	})

	// Bind inbound IPC commands from /engine or /studio-ui
	hub.SetCommandHandler(func(cmd InboundCommand) {
		switch cmd.Type {
		case "WATCH_FOLDER":
			if cmd.Path != "" {
				if err := watcher.Watch(cmd.Path); err != nil {
					log.Printf("[ra-core] watch error (%s): %v", cmd.Path, err)
					hub.Broadcast(OutboundMessage{
						Type:      "ERROR",
						Timestamp: time.Now().UnixMilli(),
						Payload:   map[string]string{"scope": "watcher", "error": err.Error()},
					})
				}
			}
		case "UNWATCH_FOLDER":
			watcher.Stop()
		case "POLL_TAILSCALE":
			go tsMonitor.PollNow(ctx)
		case "SET_POLL_INTERVAL":
			if cmd.IntervalMs >= 2000 && cmd.IntervalMs <= 60000 {
				tsMonitor.SetInterval(time.Duration(cmd.IntervalMs) * time.Millisecond)
			}
		}
	})

	// Electron already runs peer discovery in the Node engine.
	if os.Getenv("RA_CORE_TAILSCALE_POLL") != "off" {
		go tsMonitor.Start(ctx)
	}

	mux := http.NewServeMux()
	mux.HandleFunc("/ws", hub.HandleWebSocket)
	mux.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		w.Header().Set("Cache-Control", "no-store")
		w.Header().Set("X-Content-Type-Options", "nosniff")
		if r.Method != http.MethodGet {
			w.WriteHeader(http.StatusMethodNotAllowed)
			return
		}

		var mem runtime.MemStats
		runtime.ReadMemStats(&mem)
		snap := tsMonitor.Latest()

		payload := HealthPayload{
			Service:          "ra-core",
			Version:          coreVersion,
			UptimeSeconds:    int64(time.Since(startedAt).Seconds()),
			MemoryAllocMB:    float64(mem.Alloc) / (1024.0 * 1024.0),
			MemorySysMB:      float64(mem.Sys) / (1024.0 * 1024.0),
			Goroutines:       runtime.NumGoroutine(),
			WatchedFolder:    watcher.CurrentRoot(),
			TailscaleReady:   snap.Connected,
			PeerCount:        len(snap.Peers),
			ConnectedClients: hub.ClientCount(),
		}
		_ = json.NewEncoder(w).Encode(payload)
	})

	server := &http.Server{
		Addr:              addr,
		Handler:           mux,
		ReadHeaderTimeout: 5 * time.Second,
	}

	go func() {
		log.Printf("[ra-core] Listening on http://%s (WS: /ws, Health: /health)", addr)
		if err := server.ListenAndServe(); err != nil && err != http.ErrServerClosed {
			log.Fatalf("[ra-core] HTTP server error: %v", err)
		}
	}()

	sigCh := make(chan os.Signal, 1)
	signal.Notify(sigCh, os.Interrupt, syscall.SIGTERM)
	<-sigCh

	log.Println("[ra-core] Shutting down cleanly...")
	cancel()
	shutdownCtx, shutdownCancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer shutdownCancel()
	_ = server.Shutdown(shutdownCtx)
}

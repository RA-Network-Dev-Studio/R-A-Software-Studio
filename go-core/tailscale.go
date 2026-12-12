package main

import (
	"context"
	"encoding/json"
	"os/exec"
	"sync"
	"time"
)

type TailscalePeer struct {
	ID          string `json:"id"`
	HostName    string `json:"hostName"`
	DNSName     string `json:"dnsName"`
	TailscaleIP string `json:"tailscaleIp"`
	OS          string `json:"os"`
	Online      bool   `json:"online"`
	Active      bool   `json:"active"`
}

type TailscaleSnapshot struct {
	Connected    bool            `json:"connected"`
	BackendState string          `json:"backendState"`
	Self         *TailscalePeer  `json:"self,omitempty"`
	Peers        []TailscalePeer `json:"peers"`
	CheckedAt    int64           `json:"checkedAt"`
}

type rawTailscaleStatus struct {
	BackendState string `json:"BackendState"`
	Self         *struct {
		ID           string   `json:"ID"`
		HostName     string   `json:"HostName"`
		DNSName      string   `json:"DNSName"`
		TailscaleIPs []string `json:"TailscaleIPs"`
		OS           string   `json:"OS"`
		Online       bool     `json:"Online"`
	} `json:"Self"`
	Peer map[string]struct {
		ID           string   `json:"ID"`
		HostName     string   `json:"HostName"`
		DNSName      string   `json:"DNSName"`
		TailscaleIPs []string `json:"TailscaleIPs"`
		OS           string   `json:"OS"`
		Online       bool     `json:"Online"`
		Active       bool     `json:"Active"`
	} `json:"Peer"`
}

type TailscaleMonitor struct {
	mu       sync.RWMutex
	interval time.Duration
	latest   TailscaleSnapshot
	lastHash string
	onChange func(TailscaleSnapshot)
}

func NewTailscaleMonitor(interval time.Duration, onChange func(TailscaleSnapshot)) *TailscaleMonitor {
	return &TailscaleMonitor{
		interval: interval,
		latest:   TailscaleSnapshot{Peers: []TailscalePeer{}},
		onChange: onChange,
	}
}

func (tm *TailscaleMonitor) Latest() TailscaleSnapshot {
	tm.mu.RLock()
	defer tm.mu.RUnlock()
	return tm.latest
}

func (tm *TailscaleMonitor) SetInterval(d time.Duration) {
	tm.mu.Lock()
	tm.interval = d
	tm.mu.Unlock()
}

func (tm *TailscaleMonitor) Start(ctx context.Context) {
	tm.PollNow(ctx)
	for {
		tm.mu.RLock()
		wait := tm.interval
		tm.mu.RUnlock()

		select {
		case <-ctx.Done():
			return
		case <-time.After(wait):
			tm.PollNow(ctx)
		}
	}
}

func (tm *TailscaleMonitor) PollNow(parent context.Context) {
	ctx, cancel := context.WithTimeout(parent, 3*time.Second)
	defer cancel()

	snap := TailscaleSnapshot{
		Connected:    false,
		BackendState: "Stopped",
		Peers:        []TailscalePeer{},
		CheckedAt:    time.Now().UnixMilli(),
	}

	cmd := exec.CommandContext(ctx, "tailscale", "status", "--json")
	hideTailscaleConsole(cmd)
	out, err := cmd.Output()
	if err == nil && len(out) > 0 {
		var raw rawTailscaleStatus
		if jsonErr := json.Unmarshal(out, &raw); jsonErr == nil {
			snap.BackendState = raw.BackendState
			if raw.Self != nil {
				ip := ""
				if len(raw.Self.TailscaleIPs) > 0 {
					ip = raw.Self.TailscaleIPs[0]
				}
				snap.Self = &TailscalePeer{
					ID:          raw.Self.ID,
					HostName:    raw.Self.HostName,
					DNSName:     raw.Self.DNSName,
					TailscaleIP: ip,
					OS:          raw.Self.OS,
					Online:      raw.Self.Online,
					Active:      true,
				}
				snap.Connected = raw.BackendState == "Running" && ip != ""
			}

			for _, p := range raw.Peer {
				if !p.Online || len(p.TailscaleIPs) == 0 {
					continue
				}
				snap.Peers = append(snap.Peers, TailscalePeer{
					ID:          p.ID,
					HostName:    p.HostName,
					DNSName:     p.DNSName,
					TailscaleIP: p.TailscaleIPs[0],
					OS:          p.OS,
					Online:      p.Online,
					Active:      p.Active,
				})
			}
		}
	}

	tm.mu.Lock()
	tm.latest = snap
	sigBytes, _ := json.Marshal(struct {
		Connected bool
		State     string
		PeerCount int
		Peers     []TailscalePeer
	}{snap.Connected, snap.BackendState, len(snap.Peers), snap.Peers})
	sig := string(sigBytes)
	changed := sig != tm.lastHash
	tm.lastHash = sig
	tm.mu.Unlock()

	if changed && tm.onChange != nil {
		tm.onChange(snap)
	}
}

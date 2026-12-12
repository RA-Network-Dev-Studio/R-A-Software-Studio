package main

import (
	"os/exec"
	"testing"
)

func TestTailscaleCommandDoesNotCreateConsole(t *testing.T) {
	cmd := exec.Command("tailscale", "status", "--json")
	hideTailscaleConsole(cmd)
	if cmd.SysProcAttr == nil || !cmd.SysProcAttr.HideWindow || cmd.SysProcAttr.CreationFlags&createNoWindow == 0 {
		t.Fatal("Tailscale status polling must not open a console")
	}
}

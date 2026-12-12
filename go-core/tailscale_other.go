//go:build !windows

package main

import "os/exec"

func hideTailscaleConsole(_ *exec.Cmd) {}

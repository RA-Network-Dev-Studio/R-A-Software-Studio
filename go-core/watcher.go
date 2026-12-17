package main

import (
	"crypto/sha256"
	"fmt"
	"encoding/hex"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/fsnotify/fsnotify"
)

type FileChangeEvent struct {
	Action       string `json:"action"`
	RelativePath string `json:"relativePath"`
	SizeBytes    int64  `json:"sizeBytes"`
	Sha256       string `json:"sha256,omitempty"`
	Timestamp    int64  `json:"timestamp"`
}

var ignoredDirs = map[string]bool{
	".git":          true,
	"node_modules":  true,
	"dist":          true,
	"dist-release":  true,
	"dist-electron": true,
	"release":       true,
	"build":         true,
	".ra-snapshots": true,
	".next":         true,
	"target":        true,
}

type FolderWatcher struct {
	mu       sync.Mutex
	root     string
	watcher  *fsnotify.Watcher
	stopCh   chan struct{}
	debounce map[string]*time.Timer
	onEvent  func(FileChangeEvent)
}

func NewFolderWatcher(onEvent func(FileChangeEvent)) *FolderWatcher {
	return &FolderWatcher{
		debounce: make(map[string]*time.Timer),
		onEvent:  onEvent,
	}
}

func (fw *FolderWatcher) CurrentRoot() string {
	fw.mu.Lock()
	defer fw.mu.Unlock()
	return fw.root
}

func (fw *FolderWatcher) Watch(rootDir string) error {
	fw.Stop()

	cleanRoot := filepath.Clean(rootDir)
	rootInfo, err := os.Lstat(cleanRoot)
	if err != nil {
		return err
	}
	if !rootInfo.IsDir() || rootInfo.Mode()&os.ModeSymlink != 0 {
		return fmt.Errorf("watch root must be a regular directory")
	}
	cleanRoot, err = filepath.EvalSymlinks(cleanRoot)
	if err != nil {
		return err
	}
	w, err := fsnotify.NewWatcher()
	if err != nil {
		return err
	}

	// Recursively register all non-ignored directories
	err = filepath.WalkDir(cleanRoot, func(p string, d fs.DirEntry, walkErr error) error {
		if walkErr != nil {
			return nil
		}
		if d.Type()&os.ModeSymlink != 0 {
			return nil
		}
		if d.IsDir() {
			if p != cleanRoot && ignoredDirs[d.Name()] {
				return filepath.SkipDir
			}
			_ = w.Add(p)
		}
		return nil
	})
	if err != nil {
		_ = w.Close()
		return err
	}

	stopCh := make(chan struct{})
	fw.mu.Lock()
	fw.root = cleanRoot
	fw.watcher = w
	fw.stopCh = stopCh
	fw.mu.Unlock()

	go fw.loop(w, cleanRoot, stopCh)
	return nil
}

func (fw *FolderWatcher) Stop() {
	fw.mu.Lock()
	defer fw.mu.Unlock()
	if fw.stopCh != nil {
		close(fw.stopCh)
		fw.stopCh = nil
	}
	if fw.watcher != nil {
		_ = fw.watcher.Close()
		fw.watcher = nil
	}
	for k, t := range fw.debounce {
		t.Stop()
		delete(fw.debounce, k)
	}
	fw.root = ""
}

func (fw *FolderWatcher) Close() {
	fw.Stop()
}

func (fw *FolderWatcher) loop(w *fsnotify.Watcher, root string, stopCh chan struct{}) {
	for {
		select {
		case <-stopCh:
			return
		case evt, ok := <-w.Events:
			if !ok {
				return
			}
			fw.handleRawEvent(w, root, evt)
		case _, ok := <-w.Errors:
			if !ok {
				return
			}
		}
	}
}

func (fw *FolderWatcher) handleRawEvent(w *fsnotify.Watcher, root string, evt fsnotify.Event) {
	rel, err := filepath.Rel(root, evt.Name)
	if err != nil || rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator)) || filepath.IsAbs(rel) {
		return
	}
	if info, statErr := os.Lstat(evt.Name); statErr == nil && info.Mode()&os.ModeSymlink != 0 {
		return
	}
	relSlash := filepath.ToSlash(rel)
	parts := strings.Split(relSlash, "/")
	for _, part := range parts {
		if ignoredDirs[part] {
			return
		}
	}

	action := "change"
	if evt.Has(fsnotify.Create) {
		action = "add"
		if info, statErr := os.Lstat(evt.Name); statErr == nil && info.IsDir() && info.Mode()&os.ModeSymlink == 0 {
			_ = w.Add(evt.Name)
			action = "addDir"
		}
	} else if evt.Has(fsnotify.Remove) || evt.Has(fsnotify.Rename) {
		action = "unlink"
	} else if !evt.Has(fsnotify.Write) {
		return
	}

	// Debounce rapid bursts (120ms) per file to keep CPU & IPC overhead near zero
	fw.mu.Lock()
	if prev, exists := fw.debounce[relSlash]; exists {
		prev.Stop()
	}
	fullPath := evt.Name
	fw.debounce[relSlash] = time.AfterFunc(120*time.Millisecond, func() {
		fw.mu.Lock()
		delete(fw.debounce, relSlash)
		fw.mu.Unlock()

		var size int64
		var digest string
		if action != "unlink" && action != "addDir" {
			size, digest = computeStreamingSHA256(fullPath)
		}
		if fw.onEvent != nil {
			fw.onEvent(FileChangeEvent{
				Action:       action,
				RelativePath: relSlash,
				SizeBytes:    size,
				Sha256:       digest,
				Timestamp:    time.Now().UnixMilli(),
			})
		}
	})
	fw.mu.Unlock()
}

func computeStreamingSHA256(filePath string) (int64, string) {
	linkInfo, err := os.Lstat(filePath)
	if err != nil || !linkInfo.Mode().IsRegular() || linkInfo.Mode()&os.ModeSymlink != 0 {
		return 0, ""
	}
	f, err := os.Open(filePath)
	if err != nil {
		return 0, ""
	}
	defer f.Close()

	info, err := f.Stat()
	if err != nil || info.IsDir() {
		return 0, ""
	}

	hasher := sha256.New()
	buf := make([]byte, 32*1024)
	if _, err := io.CopyBuffer(hasher, f, buf); err != nil {
		return info.Size(), ""
	}
	return info.Size(), hex.EncodeToString(hasher.Sum(nil))
}

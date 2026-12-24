package release

import (
	"context"
	"testing"
)

func TestLabRequiresOptIn(t *testing.T) {
	var s Service
	if err := s.Bootstrap(context.Background(), "--lab"); err == nil {
		t.Fatal("bootstrap lab diterima tanpa token lab")
	}
	for _, auth := range []string{"", "Bearer ", "Basic abc"} {
		if _, status := s.Staff(context.Background(), auth); status != 401 {
			t.Errorf("status %d, ingin 401", status)
		}
	}
}

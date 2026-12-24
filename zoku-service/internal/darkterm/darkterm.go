// Package darkterm menetapkan latar gelap sebelum Bubble Tea sempat menanyakannya.
//
// Bubble Tea mengirim pertanyaan warna latar ke terminal di init(). Konsol Linux tidak
// menjawab, sehingga program tertahan lima detik, dan kodenya ikut tercetak pada
// perintah tanpa layar. Go menjalankan init() menurut urutan jalur impor, dan jalur
// paket ini mendahului github.com/charmbracelet/bubbletea.
package darkterm

import "github.com/charmbracelet/lipgloss"

func init() { lipgloss.SetHasDarkBackground(true) }

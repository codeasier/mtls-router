package devicecode

import (
	"strings"
	"testing"
)

func TestCodeEntry(t *testing.T) {
	for _, input := range []string{"ABCD-0123", " abcd0123 ", "abcd OI23", "abcd-ol23"} {
		if !Matches(input, "ABCD-0123") {
			t.Error(input)
		}
	}
	for _, input := range []string{"", "abcd", "abcd+0123", "abcd--0123", "abcd-0124"} {
		if Matches(input, "ABCD-0123") {
			t.Error(input)
		}
	}
	if !Matches("a-_b-icdo", "A-_B-ICDO") {
		t.Error("legacy code rejected")
	}
	for _, legacy := range []bool{false, true} {
		for i := 0; i < 64; i++ {
			code, err := Generate(legacy)
			if err != nil || !Matches(code, code) || strings.ContainsAny(code, "ILOU_") || (legacy && strings.ContainsAny(code, "0189")) {
				t.Fatal("incompatible generated code")
			}
		}
	}
}

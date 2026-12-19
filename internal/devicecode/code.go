// Package devicecode implements the shared browser handoff for native clients.
package devicecode

import (
	"crypto/rand"
	"crypto/subtle"
	"strings"
)

const MaxAttempts = 5
const alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"

func Generate(legacyEnrollment bool) (string, error) {
	var code [8]byte
	var buf [16]byte
	n := 0
	for {
		if _, err := rand.Read(buf[:]); err != nil {
			return "", err
		}
		for _, b := range buf {
			c := alphabet[b&31]
			// Legacy enrollment clients only accept digits 2 through 7.
			if legacyEnrollment && (c < '2' || c == '8' || c == '9') {
				continue
			}
			code[n] = c
			n++
			if n == len(code) {
				return string(code[:4]) + "-" + string(code[4:]), nil
			}
		}
	}
}

func Matches(input, expected string) bool {
	if len(expected) != 9 || expected[4] != '-' || len(input) > 32 {
		return false
	}
	input = strings.TrimSpace(input)
	if len(input) == 9 && (input[4] == '-' || input[4] == ' ') {
		input = input[:4] + input[5:]
	}
	if len(input) != 8 {
		return false
	}
	value := []byte(input)
	for i, c := range value {
		if c >= 'a' && c <= 'z' {
			value[i] = c - 32
		}
	}
	want := []byte(expected[:4] + expected[5:])
	// Preserve literal characters for in-flight codes from the previous generator.
	if !strings.ContainsAny(string(want), "ILO_-") {
		for i, c := range value {
			switch c {
			case 'O':
				value[i] = '0'
			case 'I', 'L':
				value[i] = '1'
			}
		}
	}
	return subtle.ConstantTimeCompare(value, want) == 1
}

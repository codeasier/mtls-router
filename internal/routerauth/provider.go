package routerauth

import (
	"context"
	"sync"
	"time"

	"github.com/codeasier/mtls-router/internal/routerenroll"
)

type credential struct {
	Token    routerenroll.GitCodeToken
	Member   Member
	Revision int64
}
type orgPolicy struct {
	Path, ID string
	Epoch    int64
}
type Provider interface {
	AuthorizationURL(string) string
	ClientID() string
	exchange(context.Context, string, orgPolicy) (credential, error)
	check(context.Context, credential, orgPolicy) (credential, error)
}
type GitCodeProvider struct {
	client   *routerenroll.GitCode
	clientID string
}

func NewGitCodeProvider(clientID, secretFile string) (*GitCodeProvider, error) {
	g, err := routerenroll.NewRouterAuthGitCode(clientID, secretFile)
	if err != nil {
		return nil, ErrUnavailable
	}
	return &GitCodeProvider{client: g, clientID: clientID}, nil
}
func (g *GitCodeProvider) AuthorizationURL(state string) string {
	return g.client.AuthorizationURL(state)
}
func (g *GitCodeProvider) ClientID() string { return g.clientID }
func (g *GitCodeProvider) exchange(ctx context.Context, code string, policy orgPolicy) (credential, error) {
	token, err := g.client.Exchange(ctx, code)
	if err != nil {
		return credential{}, ErrUnavailable
	}
	return g.check(ctx, credential{Token: token}, policy)
}
func (g *GitCodeProvider) check(ctx context.Context, previous credential, policy orgPolicy) (credential, error) {
	v := previous
	if v.Token.ExpiresAt <= time.Now().Add(time.Minute).Unix() {
		token, err := g.client.Refresh(ctx, v.Token)
		if err != nil {
			return v, ErrUnavailable
		}
		v.Token = token
	}
	a, err := g.client.User(ctx, v.Token.AccessToken)
	if err != nil || previous.Member.UserID != "" && a.ID != previous.Member.UserID {
		return v, ErrUnavailable
	}
	v.Member = Member{UserID: a.ID, Username: a.Username, OrganizationID: policy.ID}
	decision, err := g.client.Membership(ctx, v.Token.AccessToken, a, routerenroll.Policy{Path: policy.Path, BoundID: policy.ID, Epoch: policy.Epoch})
	if err != nil {
		return v, ErrUnavailable
	}
	if decision.Code == routerenroll.MembershipRequired {
		v.Member.OrganizationID = policy.ID
		return v, ErrMembership
	}
	if decision.Code != "" {
		return v, ErrUnavailable
	}
	v.Member = Member{UserID: a.ID, Username: a.Username, OrganizationID: decision.Organization.ID}
	return v, nil
}

type Service struct {
	store       *Store
	provider    Provider
	sessions    *Sessions
	now         func() time.Time
	slots       chan struct{}
	providerMu  sync.Mutex
	startMu     sync.Mutex
	startBudget float64
	startTime   time.Time
}

func NewService(store *Store, provider Provider) *Service {
	s := &Service{store: store, provider: provider, now: time.Now, slots: make(chan struct{}, MaxConcurrent), startBudget: 10, startTime: time.Now()}
	s.sessions = NewSessions(store, s.checkMember)
	return s
}
func (s *Service) Activate(ctx context.Context, path, id string) error {
	return s.sessions.Activate(ctx, path, id)
}

func (s *Service) SetMembershipTTL(ttl time.Duration) error { return s.sessions.SetMembershipTTL(ttl) }
func policyOf(d *state) orgPolicy                           { return orgPolicy{Path: d.OrgPath, ID: d.OrgID, Epoch: d.Epoch} }
func (s *Service) checkMember(ctx context.Context, user string) (Member, error) {
	s.providerMu.Lock()
	defer s.providerMu.Unlock()
	var old credential
	var p orgPolicy
	err := s.store.view(ctx, func(d *state) error {
		p = policyOf(d)
		var ok bool
		old, ok = d.Credentials[user]
		if !ok {
			return ErrUnavailable
		}
		return nil
	})
	if err != nil || s.provider == nil {
		return Member{}, ErrUnavailable
	}
	v, checkErr := s.provider.check(ctx, old, p)
	err = s.store.update(ctx, func(d *state) error {
		if policyOf(d) != p || d.Credentials[user].Revision != old.Revision {
			return ErrUnavailable
		}
		v.Revision = old.Revision + 1
		d.Credentials[user] = v
		return nil
	})
	if err != nil {
		return Member{}, err
	}
	return v.Member, checkErr
}

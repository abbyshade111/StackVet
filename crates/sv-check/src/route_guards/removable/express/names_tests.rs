//! Which names look like a sign-in check's.

use super::looks_like_one;

#[test]
fn a_name_that_says_a_sign_in_is_asked_for_looks_like_one() {
    for name in [
        "caldavAuth",
        "isAuthenticatedOrSyncApiKey",
        "requireRecentAuth",
        "authenticateMcpRequest",
        "verifyJWTToken",
        "api_auth",
        "adminAuthMiddleware",
        "requireAdminLogin",
        "ensureUserLoggedIn",
    ] {
        assert!(looks_like_one(name), "{name}");
    }
}

#[test]
fn a_name_that_only_has_the_word_in_it_does_not() {
    for name in [
        // How often, and not who.
        "authLimiter",
        "authenticatedApiLimiter",
        "authRateLimit",
        // Pages, and what answers one.
        "authRouter",
        "verifyPasskeyAuthenticationHandler",
        "getAuthStatus",
        "loginPage",
        "authController",
        // The opposite, or open to a stranger.
        "isNotAuthenticated",
        "isUnauthenticated",
        "optionalAuth",
        "ensureGuestAuth",
        // What begins a sign-in.
        "googleOAuth",
        "githubAuth",
        "initiateAuth",
        "oauthCheck",
        // Something else altogether.
        "author",
        "requireAuthor",
        "authorize",
        "csrfToken",
        "requireAdmin",
        "",
    ] {
        assert!(!looks_like_one(name), "{name}");
    }
}

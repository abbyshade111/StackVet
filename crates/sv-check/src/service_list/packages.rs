//! Packages made for one outside service. That one is installed says nothing of whether it is called (ADR-185).

/// Where a service's own package sends what it is given, unless the app sets another address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// One address for everybody.
    Host(&'static str),
    /// An address of the customer's own, or one for each region, under this.
    Under(&'static str),
}

pub struct Service {
    pub name: &'static str,
    pub at: At,
    /// It answers for AI models.
    pub ai: bool,
    /// Each with its ecosystem. One that ends in `*` stands for every package that begins with it.
    pub packages: &'static [(&'static str, &'static str)],
}

const fn at(
    name: &'static str,
    host: &'static str,
    packages: &'static [(&'static str, &'static str)],
) -> Service {
    Service {
        name,
        at: At::Host(host),
        ai: false,
        packages,
    }
}

const fn under(
    name: &'static str,
    domain: &'static str,
    packages: &'static [(&'static str, &'static str)],
) -> Service {
    Service {
        name,
        at: At::Under(domain),
        ai: false,
        packages,
    }
}

const fn ai(service: Service) -> Service {
    Service {
        ai: true,
        ..service
    }
}

pub const SERVICES: &[Service] = &[
    at(
        "Stripe",
        "api.stripe.com",
        &[
            ("npm", "stripe"),
            ("Python", "stripe"),
            ("Ruby", "stripe"),
            ("PHP", "stripe/stripe-php"),
        ],
    ),
    under(
        "PayPal",
        "paypal.com",
        &[("npm", "@paypal/checkout-server-sdk")],
    ),
    ai(at(
        "OpenAI",
        "api.openai.com",
        &[("npm", "openai"), ("Python", "openai")],
    )),
    ai(at(
        "Anthropic",
        "api.anthropic.com",
        &[("npm", "@anthropic-ai/sdk"), ("Python", "anthropic")],
    )),
    ai(at(
        "Google's Gemini API",
        "generativelanguage.googleapis.com",
        &[
            ("npm", "@google/generative-ai"),
            ("Python", "google-generativeai"),
        ],
    )),
    ai(at(
        "Cohere",
        "api.cohere.com",
        &[("npm", "cohere-ai"), ("Python", "cohere")],
    )),
    ai(at(
        "Mistral",
        "api.mistral.ai",
        &[("npm", "@mistralai/mistralai"), ("Python", "mistralai")],
    )),
    ai(at(
        "Groq",
        "api.groq.com",
        &[("npm", "groq-sdk"), ("Python", "groq")],
    )),
    ai(at(
        "Replicate",
        "api.replicate.com",
        &[("npm", "replicate"), ("Python", "replicate")],
    )),
    at(
        "SendGrid",
        "api.sendgrid.com",
        &[("npm", "@sendgrid/mail"), ("Python", "sendgrid")],
    ),
    at(
        "Resend",
        "api.resend.com",
        &[("npm", "resend"), ("Python", "resend")],
    ),
    at("Postmark", "api.postmarkapp.com", &[("npm", "postmark")]),
    under("Mailgun", "mailgun.net", &[("npm", "mailgun.js")]),
    at(
        "Twilio",
        "api.twilio.com",
        &[("npm", "twilio"), ("Python", "twilio")],
    ),
    at(
        "Slack",
        "slack.com",
        &[("npm", "@slack/web-api"), ("Python", "slack-sdk")],
    ),
    at(
        "GitHub",
        "api.github.com",
        &[
            ("npm", "@octokit/rest"),
            ("npm", "octokit"),
            ("Python", "PyGithub"),
        ],
    ),
    at(
        "Cloudinary",
        "api.cloudinary.com",
        &[("npm", "cloudinary"), ("Python", "cloudinary")],
    ),
    under(
        "Supabase",
        "supabase.co",
        &[("npm", "@supabase/supabase-js"), ("Python", "supabase")],
    ),
    under(
        "Firebase",
        "googleapis.com",
        &[("npm", "firebase"), ("npm", "firebase-admin")],
    ),
    under(
        "Auth0",
        "auth0.com",
        &[
            ("npm", "@auth0/*"),
            ("npm", "auth0"),
            ("npm", "auth0-js"),
            ("Python", "auth0-python"),
        ],
    ),
    under(
        "Sentry",
        "sentry.io",
        &[("npm", "@sentry/*"), ("Python", "sentry-sdk")],
    ),
    under(
        "PostHog",
        "posthog.com",
        &[
            ("npm", "posthog-js"),
            ("npm", "posthog-node"),
            ("Python", "posthog"),
        ],
    ),
    under(
        "Amazon Web Services",
        "amazonaws.com",
        &[
            ("npm", "@aws-sdk/client-*"),
            ("npm", "aws-sdk"),
            ("Python", "boto3"),
        ],
    ),
    under("Algolia", "algolia.net", &[("npm", "algoliasearch")]),
    under(
        "Pusher",
        "pusher.com",
        &[("npm", "pusher"), ("npm", "pusher-js")],
    ),
    under(
        "Pinecone",
        "pinecone.io",
        &[
            ("npm", "@pinecone-database/pinecone"),
            ("Python", "pinecone"),
        ],
    ),
    under("Upstash", "upstash.io", &[("npm", "@upstash/redis")]),
];

/// The service `package` is made for.
pub fn made_for(ecosystem: &str, package: &str) -> Option<&'static Service> {
    // Python reads `slack_sdk`, `slack-sdk`, and `Slack.SDK` as one name.
    let plain = |name: &str| match ecosystem {
        "Python" => name.to_ascii_lowercase().replace(['_', '.'], "-"),
        _ => name.to_ascii_lowercase(),
    };
    let package = plain(package.split('[').next().unwrap_or(package));
    SERVICES.iter().find(|s| {
        s.packages.iter().any(|(of, name)| {
            *of == ecosystem
                && match name.strip_suffix('*') {
                    Some(start) => package.starts_with(&plain(start)),
                    None => package == plain(name),
                }
        })
    })
}

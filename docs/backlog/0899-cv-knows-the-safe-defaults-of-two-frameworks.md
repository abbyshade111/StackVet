# cv knows the safe defaults of two frameworks

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 2). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each framework's rule wants
its documentation read and its requirement cited with care.

**What happens.** A setting that is missing and defaults to unsafe is `cv`'s own idea, and it covers part of Django
and one other. Flask's cookie settings, Next.js, Rails' `force_ssl`, and Laravel's `APP_DEBUG` are not read.

**What to do.** One rule for each, small, with the framework's default and since which version.

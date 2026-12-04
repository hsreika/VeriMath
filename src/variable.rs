/// TeX spelling and borrowed polynomial counterexample for a declared Greek
/// letter. Variant forms use the distinct code points in the unicode-math table.
pub(crate) struct GreekLetter {
    pub command: &'static str,
    pub at_zero: &'static str,
}

pub(crate) fn greek(letter: char) -> Option<GreekLetter> {
    macro_rules! alphabet {
        ($($symbol:literal => $name:ident),+ $(,)?) => {
            match letter {
                $($symbol => Some(GreekLetter {
                    command: concat!("\\", stringify!($name)),
                    at_zero: concat!($symbol, " = 0"),
                }),)+
                _ => None,
            }
        };
    }
    // Lowercase π is always the mathematical constant.
    alphabet!(
        'α' => alpha, 'β' => beta, 'γ' => gamma, 'δ' => delta, 'ε' => varepsilon,
        'ζ' => zeta, 'η' => eta, 'θ' => theta, 'ι' => iota, 'κ' => kappa,
        'λ' => lambda, 'μ' => mu, 'ν' => nu, 'ξ' => xi, 'ο' => omicron,
        'ρ' => rho, 'σ' => sigma, 'τ' => tau, 'υ' => upsilon, 'φ' => varphi,
        'χ' => chi, 'ψ' => psi, 'ω' => omega,
        'ϵ' => epsilon, 'ϑ' => vartheta, 'ϰ' => varkappa, 'ϖ' => varpi,
        'ϱ' => varrho, 'ς' => varsigma, 'ϕ' => phi, 'ϴ' => varTheta,
        'Α' => Alpha, 'Β' => Beta, 'Γ' => Gamma, 'Δ' => Delta, 'Ε' => Epsilon,
        'Ζ' => Zeta, 'Η' => Eta, 'Θ' => Theta, 'Ι' => Iota, 'Κ' => Kappa,
        'Λ' => Lambda, 'Μ' => Mu, 'Ν' => Nu, 'Ξ' => Xi, 'Ο' => Omicron,
        'Π' => Pi, 'Ρ' => Rho, 'Σ' => Sigma, 'Τ' => Tau, 'Υ' => Upsilon,
        'Φ' => Phi, 'Χ' => Chi, 'Ψ' => Psi, 'Ω' => Omega,
    )
}

pub(crate) fn at_zero(letter: char) -> Option<&'static str> {
    const LATIN: [&str; 26] = [
        "a = 0", "b = 0", "c = 0", "d = 0", "e = 0", "f = 0", "g = 0", "h = 0", "i = 0", "j = 0",
        "k = 0", "l = 0", "m = 0", "n = 0", "o = 0", "p = 0", "q = 0", "r = 0", "s = 0", "t = 0",
        "u = 0", "v = 0", "w = 0", "x = 0", "y = 0", "z = 0",
    ];
    if letter.is_ascii_lowercase() {
        Some(LATIN[(letter as u8 - b'a') as usize])
    } else {
        greek(letter).map(|g| g.at_zero)
    }
}

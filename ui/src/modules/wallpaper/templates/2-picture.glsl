// ad: Picture
// ad.tr: Resim
// iChannel0: texture tiles
// param drift "Movement" "Hareket": 1.0 [0, 3]
// param wave "Waves" "Dalga": 0.4 [0, 1]
// param glow "Light" "Işık": 0.5 [0, 1]

// Kendi resmin için iChannel0 kutusuna tıkla.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 r = iResolution.xy, s = iChannelResolution[0].xy;
    // Resim ekranı doldurur, oranı bozulmaz.
    vec2 k = r / s;
    vec2 uv = (fragCoord - 0.5 * r) / (s * max(k.x, k.y));
    uv *= 0.93 - 0.04 * sin(iTime * 0.1 * drift);
    uv += 0.02 * drift * vec2(sin(iTime * 0.13), cos(iTime * 0.17));
    uv += wave * 0.012 * vec2(sin(uv.y * 18.0 + iTime), cos(uv.x * 14.0 + iTime * 0.8));
    vec3 col = texture(iChannel0, uv + 0.5).rgb;

    vec2 m = iMouse.x > 0.0 ? iMouse.xy : r * (0.5 + 0.3 * vec2(sin(iTime * 0.3), cos(iTime * 0.23)));
    float d = length(fragCoord - m) / r.y;
    col *= mix(1.0, 0.45 + 1.1 * exp(-d * d * 5.0), glow);
    fragColor = vec4(col, 1.0);
}

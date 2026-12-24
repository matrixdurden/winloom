// ad: Empty
// ad.tr: Boş
// param speed "Speed" "Hız": 1.0 [0, 4]
// param tint "Colour" "Renk": @accent

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float d = length(uv) - 0.25 - 0.03 * sin(atan(uv.y, uv.x) * 6.0 + iTime * speed);
    vec3 col = tint * exp(-abs(d) * 9.0);
    fragColor = vec4(col, 1.0);
}

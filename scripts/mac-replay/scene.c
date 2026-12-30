/* Test-only Bloodwarden scene adapter. Use only with the Rust ui-fixture library.
 * The Windows exporter and macOS reader share a little-endian 64-bit layout.
 * Keep one immutable synthetic frame. Never start a real vault or save events. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef uint64_t U;
enum { FIELDS = 40, MAX_NODES = 4096, MAX_BYTES = 16 * 1024 * 1024 };
static const int strings[] = {16, 17, 21, 26, 39};
enum { STRING_COUNT = sizeof(strings)/sizeof(*strings) };
static const char magic[] = "BWFX2";

#ifdef _WIN32
#ifndef BW_FIXTURE_EXPORT
#error Build only through the isolated replay.py export command
#endif

extern U bw_init(void), bw_tick(U,U,U), bw_get(U,U), bw_text(U,U,uint8_t*,U);
extern void bw_shutdown(void);

static void write_text(U index, U key, U length) {
    if (!length) return;
    if (length > MAX_BYTES) exit(4);
    uint8_t *buf = malloc(length);
    if (!buf || bw_text(index,key,buf,length) != length ||
        fwrite(buf,1,length,stdout) != length) exit(5);
    free(buf);
}

#include <fcntl.h>
#include <io.h>
int main(void) {
    size_t value_size;
    if (getenv_s(&value_size,NULL,0,"BLOODWARDEN_UI_FIXTURE") || value_size < 2 ||
        bw_init() != 3 || bw_get(0,37)) return 1;
    if (bw_tick(bw_get(0,33),bw_get(0,34),bw_get(0,22)) != 1) return 2;
    const U count = bw_get(0,0);
    if (!count || count > MAX_NODES) return 3;
    _setmode(_fileno(stdout), _O_BINARY);
    fwrite(magic,1,sizeof(magic),stdout);
    fwrite(&count,sizeof(count),1,stdout);
    const U png = bw_get(0,35);
    fwrite(&png,sizeof(png),1,stdout);
    write_text(0,35,png);
    for (U i = 0; i < count; ++i) {
        U fields[FIELDS];
        for (U f = 0; f < FIELDS; ++f) fields[f] = bw_get(i,f);
        fwrite(fields,sizeof(fields),1,stdout);
        for (unsigned j = 0; j < STRING_COUNT; ++j)
            write_text(i,strings[j],fields[strings[j]]);
    }
    bw_shutdown();
    return ferror(stdout) || fflush(stdout) != 0;
}

#else

typedef struct { U fields[FIELDS]; uint8_t *text[STRING_COUNT]; } Node;
static Node *nodes;
static U count, remaining;
static uint8_t *brand;
static int ticks;
static U bounds;

static void read_data(FILE *in, void *dst, U bytes) {
    if (bytes > remaining || fread(dst,1,bytes,in) != bytes) abort();
    remaining -= bytes;
}

static uint8_t *read_text(FILE *in, U bytes) {
    if (!bytes) return NULL;
    if (bytes > remaining) abort();
    uint8_t *buf = malloc(bytes);
    if (!buf) abort();
    read_data(in,buf,bytes);
    return buf;
}

U bw_init(void) {
    FILE *in = fopen("scene.bwf","rb");
    if (!in) return 0;
    remaining = MAX_BYTES;
    char tag[sizeof(magic)];
    read_data(in,tag,sizeof(tag));
    read_data(in,&count,sizeof(count));
    if (memcmp(tag,magic,sizeof(tag)) || !count || count > MAX_NODES) abort();
    U png;
    read_data(in,&png,sizeof(png));
    brand = read_text(in,png);
    nodes = calloc(count,sizeof(Node));
    if (!nodes) abort();
    for (U i=0; i<count; ++i) {
        Node *n = nodes+i;
        read_data(in,n->fields,sizeof(n->fields));
        if (n->fields[0] != count || n->fields[35] != png || n->fields[37]) abort();
        for (unsigned j=0; j<STRING_COUNT; ++j) n->text[j] = read_text(in,n->fields[strings[j]]);
    }
    if (fgetc(in) != EOF || fclose(in)) abort();
    ticks = 0;
    bounds = 0;
    return 3;
}

U bw_tick(U w,U h,U dark) {
    if (w != nodes[0].fields[33] || h != nodes[0].fields[34] || dark != nodes[0].fields[22]) return 2;
    /* Fixture mode requests three ticks. Bound the normal UI loop as well. */
    if (++ticks > 8) return 2;
    return ticks == 1;
}

U bw_get(U i,U f) { return i<count && f<FIELDS ? nodes[i].fields[f] : 0; }

U bw_text(U i,U f,uint8_t *out,U cap) {
    U n = bw_get(i,f);
    if (!n || !out || n > cap) return 0;
    const uint8_t *src = f == 35 ? brand : NULL;
    for (unsigned j=0; j<STRING_COUNT; ++j) if (f == strings[j]) src = nodes[i].text[j];
    if (!src) return 0;
    memcpy(out,src,n);
    return n;
}

void bw_bounds(U id,U x,U y,U w,U h) { ++bounds; }
void bw_event(U kind,U id,U v,const uint8_t *p,U len) {}

void bw_shutdown(void) {
    fprintf(stderr,"BW_REPLAY ticks=%d bounds=%llu\n",ticks,(unsigned long long)bounds);
    for (U i=0; i<count; ++i)
        for (unsigned j=0; j<STRING_COUNT; ++j) free(nodes[i].text[j]);
    free(nodes);
    free(brand);
    nodes = NULL;
    brand = NULL;
    count = 0;
}
#endif

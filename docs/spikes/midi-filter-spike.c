/* Phase-0-Spike: MIDI über pw_filter. Modus "src <midi|ump>": sendet alle 0,25 s CC 7 (Wert
 * steigend) auf Kanal 1 und Note 36. Modus "sink": druckt Typ und Bytes jedes Kontrollereignisses. */
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <pipewire/pipewire.h>
#include <pipewire/filter.h>
#include <spa/pod/builder.h>
#include <spa/pod/iter.h>
#include <spa/control/control.h>
#ifndef SPA_CONTROL_UMP
#define SPA_CONTROL_UMP 4
#endif

struct data { struct pw_main_loop *loop; struct pw_filter *f; void *port; int src; int ump; uint64_t frames; int val; };

static void on_process(void *ud, struct spa_io_position *pos) {
    struct data *d = ud;
    uint32_t n = pos ? pos->clock.duration : 1024;
    struct pw_buffer *b = pw_filter_dequeue_buffer(d->port);
    if (!b) return;
    struct spa_data *sd = &b->buffer->datas[0];
    if (d->src) {
        struct spa_pod_builder bld;
        struct spa_pod_frame fr;
        spa_pod_builder_init(&bld, sd->data, sd->maxsize);
        spa_pod_builder_push_sequence(&bld, &fr, 0);
        d->frames += n;
        if (d->frames >= 12000) {
            d->frames = 0;
            d->val = (d->val + 16) & 127;
            uint8_t cc[3] = {0xB0, 7, (uint8_t)d->val};
            uint8_t on[3] = {0x90, 36, 100};
            if (d->ump) {
                uint32_t u1 = 0x20000000u | (cc[0] << 16) | (cc[1] << 8) | cc[2];
                uint32_t u2 = 0x20000000u | (on[0] << 16) | (on[1] << 8) | on[2];
                spa_pod_builder_control(&bld, 0, SPA_CONTROL_UMP);
                spa_pod_builder_bytes(&bld, &u1, 4);
                spa_pod_builder_control(&bld, 1, SPA_CONTROL_UMP);
                spa_pod_builder_bytes(&bld, &u2, 4);
            } else {
                spa_pod_builder_control(&bld, 0, SPA_CONTROL_Midi);
                spa_pod_builder_bytes(&bld, cc, 3);
                spa_pod_builder_control(&bld, 1, SPA_CONTROL_Midi);
                spa_pod_builder_bytes(&bld, on, 3);
            }
        }
        spa_pod_builder_pop(&bld, &fr);
        sd->chunk->offset = 0;
        sd->chunk->size = bld.state.offset;
        sd->chunk->stride = 1;
    } else {
        struct spa_pod *pod = spa_pod_from_data(sd->data, sd->maxsize, sd->chunk->offset, sd->chunk->size);
        if (pod && spa_pod_is_sequence(pod)) {
            struct spa_pod_control *c;
            SPA_POD_SEQUENCE_FOREACH((struct spa_pod_sequence *)pod, c) {
                uint8_t *p = SPA_POD_BODY(&c->value);
                uint32_t sz = SPA_POD_BODY_SIZE(&c->value);
                printf("type=%u (%s) size=%u bytes:", c->type,
                       c->type == SPA_CONTROL_Midi ? "Midi" : c->type == SPA_CONTROL_UMP ? "UMP" : "?", sz);
                for (uint32_t i = 0; i < sz && i < 8; i++) printf(" %02x", p[i]);
                printf("\n");
                fflush(stdout);
            }
        }
    }
    pw_filter_queue_buffer(d->port, b);
}

static const struct pw_filter_events ev = { PW_VERSION_FILTER_EVENTS, .process = on_process };

int main(int argc, char **argv) {
    struct data d = {0};
    pw_init(&argc, &argv);
    d.src = argc > 1 && !strcmp(argv[1], "src");
    d.ump = argc > 2 && !strcmp(argv[2], "ump");
    d.loop = pw_main_loop_new(NULL);
    d.f = pw_filter_new_simple(pw_main_loop_get_loop(d.loop), d.src ? "spike-src" : "spike-sink",
        pw_properties_new(PW_KEY_MEDIA_TYPE, "Midi", PW_KEY_MEDIA_CATEGORY, d.src ? "Playback" : "Capture",
                          PW_KEY_MEDIA_CLASS, d.src ? "Midi/Source" : "Midi/Sink",
                          PW_KEY_NODE_NAME, d.src ? "spike-src" : "spike-sink",
                          PW_KEY_NODE_ALWAYS_PROCESS, "true", NULL),
        &ev, &d);
    d.port = pw_filter_add_port(d.f, d.src ? PW_DIRECTION_OUTPUT : PW_DIRECTION_INPUT,
        PW_FILTER_PORT_FLAG_MAP_BUFFERS, 0,
        pw_properties_new(PW_KEY_FORMAT_DSP, "8 bit raw midi", PW_KEY_PORT_NAME, d.src ? "out" : "in", NULL), NULL, 0);
    pw_filter_connect(d.f, PW_FILTER_FLAG_RT_PROCESS, NULL, 0);
    pw_main_loop_run(d.loop);
    return 0;
}

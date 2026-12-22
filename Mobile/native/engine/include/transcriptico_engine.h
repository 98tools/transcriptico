#ifndef TRANSCRIPTICO_ENGINE_H
#define TRANSCRIPTICO_ENGINE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

void transcriptico_set_models_dir(const char *path);
void transcriptico_set_preferred(const char *json);
void transcriptico_prepare(void);
void transcriptico_start(const char *preferred_json, int auto_stop, float silence_seconds, int follow_focus);
void transcriptico_audio(const float *pcm, size_t len);
void transcriptico_stop(void);
void transcriptico_cancel(void);
void transcriptico_set_language(const char *code);
void transcriptico_detect_any(void);
void transcriptico_new_focus(void);
/* Blocks until the next engine event. The returned JSON stays valid until the next wait. */
const char *transcriptico_wait_event(void);
const char *transcriptico_transcribe_file(const char *path, const char *language);

#ifdef __cplusplus
}
#endif

#endif

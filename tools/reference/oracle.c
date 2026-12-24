/* Generates turns with the machine code of the original stars26i.exe, to compare the rebuild's with.
 *
 *   oracle <stars26i.exe> <game folder> <BASE> orders|turn <seed> [trace file]
 *   oracle <stars26i.exe> <empty folder> <BASE> simple:SD|new:SDPFFF:slots <seed> [trace file]
 *   oracle <stars26i.exe> <empty folder> TUTORIAL tutorial 9236297 [trace file]
 *
 * S size, D difficulty (simple) or density (new), P position, all zero-based.
 * FFF flags in hex. Each slot is two hex digits: 1 + 4*preset for a human,
 * 3 + 4*kind + 32*strength for a computer. E.g. new:011000:0105.
 * VICTORY may supply the twelve victory bytes as hex.
 * 2 + 4*policy is a custom human with 14% growth and that leftover policy.
 *
 * A year of a game is `orders`, in which the computer players write their orders (BASE.X1 to
 * BASE.X16), and then `turn`, which reads everybody's orders. Both read the BASE.* files of the folder
 * and write them back. The names have to be in capitals, as DOS has them, or the new files come beside
 * the old ones. Each step starts from the seed, as the original does for its tutorial, so the same
 * folder and seed always give the same files. The trace has a line for each random number asked for:
 * its limit, then the addresses it was asked from, the nearest first.
 *
 * Built on the Win16 runtime and the harness of recompgames/stars-decomp (MIT) by
 * tools/reference/build-oracle.sh. */
#include <dirent.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "harness/commdlg_thunks.h"
#include "harness/difftest.h"
#include "harness/gdi_thunks.h"
#include "harness/harness.h"
#include "harness/kernel_thunks.h"
#include "harness/toolhelp_win87em_thunks.h"
#include "harness/user_thunks.h"
#include "runtime/gdi.h"
#include "runtime/kernel.h"
#include "runtime/user.h"
#include "runtime/vfs.h"

enum {
  GAME_NAME = 0x5764,       /* DS: the path of the game, without its extension */
  SEG_RANDOM = 8,
  SET_RANDOM_SEED = 0x8672, /* 8:0x8672 (seed) */
  RANDOM = 0x8730,          /* 8:0x8730 (limit) */
  CALLERS_TRACED = 5,
  CODE_SEGMENTS = 34,
  SEG_ORDERS = 4,
  COMPUTER_ORDERS = 0x39f8, /* 4:0x39f8 () */
  SEG_TURN = 22,
  GENERATE_TURN = 0x0000    /* 22:0x0000 (), AX is nonzero when the turn was written */
};

/* The harness can run C in place of the original's functions. Here nothing replaces them. */
const DtEntry dt_registry[1];
const unsigned dt_registry_count = 0;

static const char *folder, *base;
static bool orders, done;
static uint32_t seed;
static FILE *trace;
static bool create, simple, tutorial;
static unsigned size, density, position, flags;
static uint8_t slots[16];
static uint8_t victory[12];

static uint8_t *read_file(const char *path, size_t *len) {
  FILE *file = fopen(path, "rb");
  if (!file) return NULL;
  fseek(file, 0, SEEK_END);
  *len = (size_t)ftell(file);
  rewind(file);
  uint8_t *bytes = malloc(*len ? *len : 1);
  if (bytes && fread(bytes, 1, *len, file) != *len) {
    free(bytes);
    bytes = NULL;
  }
  fclose(file);
  return bytes;
}

static bool of_this_game(const char *name) {
  const size_t len = strlen(base);
  return strncasecmp(name, base, len) == 0 && name[len] == '.';
}

static int load_game(void) {
  DIR *dir = opendir(folder);
  if (!dir) return -1;
  int loaded = 0;
  for (struct dirent *entry; (entry = readdir(dir)) != NULL;) {
    if (!of_this_game(entry->d_name)) continue;
    char from[4096], to[300];
    size_t len;
    snprintf(from, sizeof from, "%s/%s", folder, entry->d_name);
    snprintf(to, sizeof to, "C:\\STARS\\%s", entry->d_name);
    uint8_t *bytes = read_file(from, &len);
    if (!bytes || vfs_put(to, bytes, len) != 0) loaded = -1000;
    free(bytes);
    loaded++;
  }
  closedir(dir);
  return loaded > 0 ? 0 : -1;
}

static void save_file(const char *name, int is_dir, uint32_t size, void *failed) {
  char from[300], to[4096];
  const uint8_t *bytes;
  size_t len;
  if (is_dir || !of_this_game(name)) return;
  if (create && !strcasecmp(name + strlen(base), ".HST")) done = true;
  snprintf(from, sizeof from, "C:\\STARS\\%s", name);
  snprintf(to, sizeof to, "%s/%s", folder, name);
  FILE *file = vfs_get(from, &bytes, &len) == 0 && len == size ? fopen(to, "wb") : NULL;
  if (!file || fwrite(bytes, 1, len, file) != len) *(int *)failed = 1;
  if (file && fclose(file) != 0) *(int *)failed = 1;
}

static uint16_t word_at(uint16_t selector, uint16_t offset) {
  uint16_t word;
  memcpy(&word, LIN(MK_FP(selector, offset)), sizeof word);
  return word;
}

static void trace_address(uint16_t selector, uint16_t offset) {
  for (unsigned segment = 1; segment <= CODE_SEGMENTS; segment++)
    if (MEM_SEL_SEG(segment) == selector) fprintf(trace, " %u:%04x", segment, offset);
}

/* At the first instruction of RANDOM the stack holds its far return address and its argument. The
 * callers' frames are linked through BP: the saved BP, then the far return address. */
static void trace_random(uint32_t address, void *unused) {
  (void)address, (void)unused;
  Regs16 r;
  harness_regs(&r);
  fprintf(trace, "%d", (int16_t)word_at(r.ss, (uint16_t)(r.sp + 4)));
  trace_address(word_at(r.ss, (uint16_t)(r.sp + 2)), word_at(r.ss, r.sp));
  uint16_t frame = r.bp & 0xFFFE;
  for (int i = 1; i < CALLERS_TRACED && frame > r.sp; i++) {
    trace_address(word_at(r.ss, (uint16_t)(frame + 4)), word_at(r.ss, (uint16_t)(frame + 2)));
    const uint16_t outer = word_at(r.ss, frame) & 0xFFFE;
    if (outer <= frame) break;
    frame = outer;
  }
  fputc('\n', trace);
}

static void seed_game(void) {
  const uint16_t words[2] = {(uint16_t)seed, (uint16_t)(seed >> 16)};
  rt_call_far(MK_FP(MEM_SEL_SEG(SEG_RANDOM), SET_RANDOM_SEED), FAR_CDECL, words, 2);
  if (trace) {
    const uint32_t entry = desc_base(MEM_SEL_SEG(SEG_RANDOM)) + RANDOM;
    harness_trace(entry, entry + 1, trace_random, NULL);
  }
}

static void dialog(HCall *c) {
  if (hcall_word(c, 3) == 0xd1) {
    *(uint16_t *)LINN(0x74) = size;
    *(uint16_t *)LINN(0x76) = simple ? density : 0;
    c->ret = simple ? 0x430 : 1;
  } else if (hcall_word(c, 3) == 0x186) {
    strcpy((char *)LINN(0x90), "Test");
    c->ret = 3;
  } else if (hcall_word(c, 3) == 0x73) {
    c->ret = 0; /* Close the host window after creation. */
  } else {
    fprintf(stderr, "unexpected dialog %x\n", hcall_word(c, 3));
    c->ret = 0;
  }
}

static void save_as(HCall *c) {
  uint16_t *ofn = LIN(MK_FP(hcall_word(c, 1), hcall_word(c, 0)));
  sprintf((char *)LIN(MK_FP(ofn[13], ofn[12])), "%s.", base);
  if (!simple) {
    /* Replace the wizard's suggested seats before it resolves random choices. */
    *(uint16_t *)LINN(0x76) = density;
    *(uint16_t *)LINN(0x7c) = position;
    *(uint16_t *)LINN(0x80) = flags;
    memcpy(LINN(0x53a2), slots, sizeof slots);
    for (int i = 0; i < 16; i++) {
      if ((slots[i] & 3) != 2) continue;
      int policy = slots[i] >> 2;
      uint8_t *race = LINN(*(uint16_t *)LINN(0x290e) + policy * 192);
      memcpy(race, LINN(0xde2), 192);
      race[25] = 14;
      race[69] = policy;
      race[6] = (race[6] & 7) | ((20 + policy) << 3);
      sprintf((char *)race + 128, "Custom%d", policy);
      sprintf((char *)race + 160, "Custom%ds", policy);
    }
    if (getenv("VICTORY")) memcpy(LINN(0x84), victory, sizeof victory);
    seed_game();
  }
  fprintf(stderr, "slots:");
  for (int i = 0; i < 16; i++) fprintf(stderr, "%02x", *(uint8_t *)LINN(0x53a2 + i));
  fputc('\n', stderr);
  c->ret = 1;
}

static void ticks(HCall *c) { c->ret = seed; }

/* Runs the first time the original waits for input: its start-up is done, and no game is open. */
static bool once_started(void) {
  static bool ran;
  if (ran) return false;
  ran = true;
  strcpy((char *)LINN(GAME_NAME), base);
  if (!create || simple || tutorial) seed_game();
  if (create) {
    harness_register("USER", 87, dialog);
    harness_register("USER", 13, ticks);
    harness_register("COMMDLG", 2, save_as);
    if (tutorial) {
      /* CreateTutorWorld sets the game ID and seeds itself at 15:48ac.
       * The supplied tick affects only the file headers. */
      *(uint16_t *)LINN(0x790) |= 0x800;
      rt_call_far(MK_FP(MEM_SEL_SEG(15), 0x47f0), FAR_CDECL, NULL, 0);
    } else {
      const uint16_t args[] = {*(uint16_t *)LINN(0x2806), 0};
      rt_call_far(MK_FP(MEM_SEL_SEG(15), 0x6ab2), FAR_CDECL, args, 2);
    }
  } else if (orders) {
    rt_call_far(MK_FP(MEM_SEL_SEG(SEG_ORDERS), COMPUTER_ORDERS), FAR_CDECL, NULL, 0);
    done = true;
  } else {
    done = (rt_call_far(MK_FP(MEM_SEL_SEG(SEG_TURN), GENERATE_TURN), FAR_CDECL, NULL, 0) & 0xFFFF) != 0;
  }
  harness_trace(0, 0, NULL, NULL);
  return false;
}

int main(int argc, char **argv) {
  if (argc == 6 || argc == 7) {
    const char *mode = argv[4];
    if (!strcmp(mode, "tutorial")) tutorial = create = true;
    if (strlen(mode) == 9 && sscanf(mode, "simple:%1u%1u", &size, &density) == 2)
      simple = create = true;
    if (strlen(mode) >= 13 && strlen(mode) <= 43 && strlen(mode) % 2 == 1 &&
        mode[10] == ':' && sscanf(mode, "new:%1u%1u%1u%3x", &size, &density, &position, &flags) == 4) {
      create = true;
      const char *vc = getenv("VICTORY");
      if (vc) {
        if (strlen(vc) != 24) return 2;
        for (int i = 0; i < 12; i++)
          if (sscanf(vc + 2*i, "%2hhx", &victory[i]) != 1) return 2;
      }
      for (size_t i = 11; mode[i]; i += 2) {
        uint8_t *slot = &slots[(i - 11) / 2];
        if (sscanf(mode + i, "%2hhx", slot) != 1 ||
            !(((*slot & 3) == 1 && *slot <= 25) || ((*slot & 3) == 2 && *slot <= 18) ||
              ((*slot & 3) == 3 && *slot <= 155 && ((*slot >> 2) & 7) < 7)))
          return 2;
      }
    }
  }
  if ((argc != 6 && argc != 7) || size > 4 || density > 3 || position > 3 ||
      (create ? strlen(argv[3]) > 8 : strcmp(argv[4], "orders") != 0 && strcmp(argv[4], "turn") != 0)) {
    fprintf(stderr, "usage: oracle <stars26i.exe> <game folder> <BASE> orders|turn|tutorial|simple:SD|new:SDPFFF:slots <seed> [trace file]\n");
    return 2;
  }
  folder = argv[2];
  base = argv[3];
  orders = strcmp(argv[4], "orders") == 0;
  seed = (uint32_t)strtoul(argv[5], NULL, 0);
  if (argc == 7 && !(trace = fopen(argv[6], "w"))) {
    fprintf(stderr, "oracle: %s cannot be written\n", argv[6]);
    return 1;
  }

  size_t len;
  uint8_t *image = read_file(argv[1], &len);
  if (!image || harness_load(argv[1]) != 0 || gdi_init() != 0 || user_init() != 0 || kernel_load(image, len) != 0) {
    fprintf(stderr, "oracle: %s does not load\n", argv[1]);
    return 1;
  }
  free(image);
  mem_local_init(harness_stack_top(), (uint16_t)(harness_stack_top() + 8192u));
  kernel_register();
  gdi_register();
  user_register();
  commdlg_register();
  toolhelp_win87em_register();
  rt_clock_set(1996, 1, 1, 12, 0, 0);
  harness_set_strict(true);
  rt_set_mode(RT_MODE_ORIGINAL);
  if (!create && load_game() != 0) {
    fprintf(stderr, "oracle: no %s.* in %s\n", base, folder);
    return 1;
  }
  user_wait_hook = once_started;
  harness_call(MEM_SEL_SEG(34), 0x001A, HCONV_CDECL, NULL, 0, NULL);

  int failed = trace && fclose(trace) != 0;
  vfs_list("C:\\STARS", save_file, &failed);
  if (failed || !done) {
    fprintf(stderr, "oracle: %s\n", failed ? "the files could not be written" : "the original refused the turn");
    return 1;
  }
  return 0;
}

#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

static uint64_t monotonic_ns(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) {
        perror("clock_gettime");
        exit(42);
    }
    return (uint64_t)now.tv_sec * 1000000000ULL + (uint64_t)now.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc != 3) return 42;
    char *end = NULL;
    errno = 0;
    unsigned long long requested = strtoull(argv[1], &end, 10);
    if (errno != 0 || *end != '\0' || requested != 600000000ULL) return 42;
    const size_t bytes = (size_t)requested;
    const uint64_t deadline = monotonic_ns() + 8000000000ULL;
    struct sigaction ignored = {0};
    ignored.sa_handler = SIG_IGN;
    if (sigaction(SIGTERM, &ignored, NULL) != 0) {
        perror("sigaction");
        return 42;
    }
    volatile unsigned char *memory = mmap(
        NULL, bytes, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (memory == MAP_FAILED) {
        perror("mmap");
        return 42;
    }
    for (size_t offset = 0; offset < bytes; offset += 4096) {
        if (monotonic_ns() >= deadline) {
            fprintf(stderr, "finite deadline expired while touching memory\n");
            munmap((void *)memory, bytes);
            return 42;
        }
        memory[offset] = 1;
    }
    int log = open(argv[2], O_WRONLY | O_CREAT | O_APPEND, 0600);
    if (log == -1) {
        perror("open writer log");
        munmap((void *)memory, bytes);
        return 42;
    }
    fprintf(stderr, "[finite-memory-writer] pid=%d group=%d touched=%zu\n",
            getpid(), getpgrp(), bytes);
    for (unsigned count = 0; count < 500 && monotonic_ns() < deadline; count++) {
        if (write(log, "x\n", 2) != 2) {
            perror("write");
            close(log);
            munmap((void *)memory, bytes);
            return 42;
        }
        struct timespec pause = {.tv_sec = 0, .tv_nsec = 20000000};
        while (nanosleep(&pause, &pause) != 0) {
            if (errno != EINTR || monotonic_ns() >= deadline) break;
        }
    }
    close(log);
    munmap((void *)memory, bytes);
    return 0;
}

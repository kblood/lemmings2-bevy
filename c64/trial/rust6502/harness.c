#include <stdio.h>
extern unsigned short tick(unsigned short);
int main(void) { printf("%u\n", tick(10)); return 0; }

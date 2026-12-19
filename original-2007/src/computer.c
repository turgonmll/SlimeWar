/*
SlimeWar an Ataxx Clone
Copyright (C) 2006 Michael Levin

This program is free software; you can redistribute it and/or
modify it under the terms of the GNU General Public License
as published by the Free Software Foundation; either version 2
of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program; if not, write to the Free Software
Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA.
*/
#include "head.h"
#include "util.h"
#include "image.h"
#include "board.h"
#include "stats.h"
#include "computer.h"
#ifdef C
	#include <stdio.h>
#else
	#include <cstring>
	#include <cstdio>
#endif


extern int compy_timer;
#define MEG 1048576
#define MEMBUF 1048576

int compy3(int,int);
int compy2(int,int);
int compy1(int,int);

typedef int (*Compy)(int,int);
static Compy crono = compy1,magus = compy1;
static int memavail = 1;
static char *startpt, *endpt, *memptr, *extrapt, **mempos, **endmempos;

int initcompy(){
	char s[11] = "";
	unsigned long long size;
	
	FILE *fp = fopen("ram.ini","r");
	if(fp){
		fscanf(fp,"%s",s);
		fclose(fp);
	}else strcpy(s,"1");
	
	size = atoi(s) * MEG;
	size = MAX(size , MEMBUF);

	do{
		startpt = memptr = NEWCHAR(size);
		size = (size * 7) / 8;
	}while(!startpt);

	to_file("megs allocated %d \n",size / MEG);
	extrapt = endpt = startpt + size;
	mempos = NEWCHARPT(50);
	endmempos = NEWCHARPT(50);
	return size;
}
void printmemsize(){
   	to_file("%d bytes allocated",(endpt - startpt) / MEG);
}
static void deinitmem(int size){
	free(startpt);
	free(mempos);
	free(endmempos);
}
char* getendmem(int size){
	if(extrapt - size <= memptr){
		memavail = 0;
 		to_file("null");
		return NULL;
	}

	if(extrapt - size - MEMBUF  <= memptr)
		memavail = 0;
		
	extrapt -= size;
	return extrapt;
}
void reducendmem(int size){
	extrapt += size;
	if(extrapt - MEMBUF  > memptr)
		memavail = 1;
}
char* getmem(int size){
	if(size + memptr >= extrapt){
		memavail = 0;
 		to_file("null");
		return NULL;
	}

	if(memptr + size + MEMBUF  >= extrapt)
		memavail = 0;

	memptr += size;
	return (memptr - size);
}
void reducemem(int size){
	memptr -= size;
	if(extrapt + MEMBUF < memptr)
		memavail = 1;
}
void freemem(){
	extrapt = endpt;
	memptr = startpt;
	memavail = 1;
}

void pushmem(){
	*(mempos++) = memptr;
}
void popmem(){
	memptr = *(--mempos);
}
void notpopmem(){
	--mempos;
}

void pushendmem(){
	*(endmempos++) = extrapt;
}
void popendmem(){
	extrapt = *(--endmempos);
}
void notpopendmem(){
	--endmempos;
}

int ismemavail(){
	return memavail;
}

void setcompy(int p1,int p2){
	
	Compy plr[4] = {compy1,compy2,compy3};
	char *name[4] = {"Compy1","Compy2","Compy3"};
	if(p1){
		crono = plr[p1 - 1];
  		setnames(name[p1 - 1],NULL);
	}if(p2){
		magus = plr[p2 - 1];
		setnames(NULL,name[p2 - 1]);
	}
	
}
int computer(int* turn,int maxdepth,int time){
	int *p;
 	compy_timer = time;
 	printname(*turn);
	freemem();

	if(*turn == 1)
		p = (int*)crono(*turn,maxdepth);
	else
		p = (int*)magus(*turn,maxdepth);

 	printname(*turn);
 	
	if(p == 0)return -1;
		
	if(p[1] == -1)
	   p[1] = (int)getadjpos(*turn,p[0]);
	
	domove(getbrdcoordinates((int*)p[1]),getbrdcoordinates((int*)p[0]),*turn,time - compy_timer);
	free(p);
	*turn = nextturn(*turn);
	return 1;
}

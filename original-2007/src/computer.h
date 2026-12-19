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

#ifndef COMPUTER_H
#define COMPUTER_H

int initcompy();
static void deinitmem(int size);
char* getendmem(int size);
void reducendmem(int size);
char* getmem(int size);
void reducemem(int size);
static void freemem();
void pushmem();
void popmem();
void notpopmem();
void pushendmem();
void popendmem();
void notpopendmem();
int ismemavail();
void setcompy(int p1,int p2);
int computer(int* turn,int maxdepth,int time);
void printmemsize();

#endif

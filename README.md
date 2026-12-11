# Holding Pattern

Holding Pattern is a standalone live music performance application for Flipper One

It has not been tested on actual hardware

It is inspired by the simple gestural interface of [Propellerhead's Figure](http://propellerhead-hamtaro.us-east-1.s3.amazonaws.com/production/manuals/figure/introduction/index.html).

It is build with the naive optimistic expectation that this [Rust port](https://github.com/sourcebox/mi-plaits-dsp-rs/tree/d615458aab7239eee544811de8d76ae7ac6b07db) of the beautiful [Plaits](https://github.com/pichenettes/eurorack/tree/f4cfa7697095a28d292bff758beb51deb49b5a86/plaits) eurorack module will work just fine on Flipper One

It is powered by various generative algorithms that originate in the [Hemisphere Suite](https://github.com/Chysn/O_C-HemisphereSuite/tree/893deeb27ecacddad638ff9180f244a411623e35), an alternative firmware for the [Ornament & Crime](https://ornament-and-cri.me) eurorack module

It is not another handheld tracker

It is meant to be fun to use when there is nothing else to do

It is free software

It is built on top of really fucking great free software. [Licenses and attribution](docs/Attribution.md)

```rust
|                                        |                                  ||                                          
||||                                     |                                  ||                                          
/*##*/                                   |                                  ||                                          
/*####*/                                 |                                  ||                                          
//######################################################################################################################
/*#########*/                            |                                  ||                                          
/*###########*/                          |                                  ||                                          
/*#############*/                        |                                  ||                 8                        
/*###############*/                      |                                  ||                 8                        
/*#################*/                    |                                  ||                 8                        
/*####################*/                 |                                  ||                 88                       
/*######################*/               |                                  ||                 88                       
/*########################*/             |                                  ||                888                       
/*##########################*/           |                                  ||                888              //#######
/*##################*/MMMM /*#*/         |                                  ||            888888888888  /*##*/ //#######
/*################*/MMMMM|MMM|||||       |                                  ||  888    88888888888888888 /*#*/ //#######
/*################*/MMM||MMM /*###*/     |   8                              ||        888       8    8 88 |||| //#######
/*###############*/MMMMMMMM /*#######*/  |   8888888888888888888            ||       888888888888888888888 ||| //#######
/*#############*/MMMMMMM /*#############*/               88     888888888888||88888888888888888888888888888 || //#######
/*###########*/MMMMMMMMMMM /*###########*/                          888   88||   88888888888888888888888888888          
/*###########*/MMMMMMMMMMMM /*###########*/                        88       ||    88  8 8888888888888888 8  88          
/*############*/MMMMMMMMMMMMM /*#*/MMMM||||                        88       ||    888       88888888       888          
/*############*/MMMMMMMMMMMMMMMMMMMMMMMMMMMMMM|                      88   88||  888888         88         88888         
/*#############*/MMMMMMMMMMMMMMMMMMMMMMMMMMMMMM|                            ||  888888       888888       88888         
/*##############*/MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM /*########################################*/8||88 //##################
/*###############*/MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM|                         ||                                          
/*#####################################*/MMMMMMMMMMM                        ||                                          
/*#############################*/MMMM||||MMMMMMMMMMMM //################################################################
/*###########################*/MMMMMMMM|||MMMMM|||MMMMMMM //############################################################
/*##########################*/MMMMMMMMMM||MMMMM||||MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM
/*#########################*/MMMMMMMMMMM||MMMMM /*#####*/MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM
/*#########################*/MMMMMMMMMMM||MMMMMMMMMM||MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM
MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM
```

![Holding Pattern panel navigation overview](docs/ui-navigation/Overview.png)

[Project overview](docs/OVERVIEW.md)
